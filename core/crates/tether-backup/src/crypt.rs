//! Streaming authenticated encryption for backup files.

use std::io::{self, Read, Write};

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    ChaCha20Poly1305,
    aead::{
        OsRng,
        generic_array::GenericArray,
        rand_core::RngCore,
        stream::{DecryptorBE32, EncryptorBE32, Nonce as StreamNonce, StreamBE32},
    },
};
use zeroize::Zeroizing;

use crate::BackupError;

/// The number of plaintext bytes in each non-final stream chunk.
const CHUNK_SIZE: usize = 65_536;

/// The backup encryption magic.
const MAGIC: &[u8; 6] = b"TBKE1\n";

const KDF_ID: u8 = 1;
const SALT_SIZE: usize = 16;
const NONCE_PREFIX_SIZE: usize = 7;
const TAG_SIZE: usize = 16;
const CIPHERTEXT_CHUNK_SIZE: usize = CHUNK_SIZE + TAG_SIZE;
const HEADER_REST_SIZE: usize = 1 + 12 + SALT_SIZE + NONCE_PREFIX_SIZE;
const MAX_MEMORY_KIB: u32 = 262_144;
const MAX_ITERATIONS: u32 = 10;
const MAX_PARALLELISM: u32 = 4;

/// Argon2id parameters stored in an encrypted backup header.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KdfParams {
    /// Memory cost in KiB.
    pub memory_kib: u32,
    /// Number of Argon2id iterations.
    pub iterations: u32,
    /// Argon2id parallelism.
    pub parallelism: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        Self {
            memory_kib: 19_456,
            iterations: 2,
            parallelism: 1,
        }
    }
}

type StreamNonceType = StreamNonce<ChaCha20Poly1305, StreamBE32<ChaCha20Poly1305>>;
type StreamEncryptor = EncryptorBE32<ChaCha20Poly1305>;
type StreamDecryptor = DecryptorBE32<ChaCha20Poly1305>;

struct Header {
    params: KdfParams,
    salt: [u8; SALT_SIZE],
    nonce_prefix: [u8; NONCE_PREFIX_SIZE],
}

/// Encrypts a reader into a backup using the default Argon2id parameters.
///
/// # Errors
///
/// Returns an error for an empty passphrase, unsupported KDF parameters, or an I/O failure.
pub fn encrypt<R: Read, W: Write>(
    reader: R,
    writer: W,
    passphrase: &str,
) -> Result<(), BackupError> {
    encrypt_with(reader, writer, passphrase, KdfParams::default())
}

/// Encrypts a reader into a backup using caller-selected Argon2id parameters.
///
/// # Errors
///
/// Returns an error for an empty passphrase, unsupported KDF parameters, or an I/O failure.
pub fn encrypt_with<R: Read, W: Write>(
    mut reader: R,
    mut writer: W,
    passphrase: &str,
    params: KdfParams,
) -> Result<(), BackupError> {
    ensure_passphrase(passphrase)?;
    validate_params(params)?;

    let mut salt = [0; SALT_SIZE];
    let mut nonce_prefix = [0; NONCE_PREFIX_SIZE];
    fill_random(&mut salt);
    fill_random(&mut nonce_prefix);
    let key = derive_key(passphrase, &salt, params)?;
    let nonce = stream_nonce(nonce_prefix);
    let mut encryptor: StreamEncryptor = EncryptorBE32::new(&key_array(&key), &nonce);
    write_header(&mut writer, params, &salt, nonce_prefix)?;

    let mut pending = None;
    loop {
        let mut chunk = vec![0; CHUNK_SIZE];
        let length = fill_chunk(&mut reader, &mut chunk, &mut pending)?;
        if length < CHUNK_SIZE {
            let ciphertext = encryptor
                .encrypt_last(&chunk[..length])
                .map_err(|_| BackupError::Corrupt)?;
            writer.write_all(&ciphertext).map_err(io_error)?;
            return Ok(());
        }

        let mut lookahead = [0; 1];
        let read = reader.read(&mut lookahead).map_err(io_error)?;
        if read == 0 {
            let ciphertext = encryptor
                .encrypt_next(chunk.as_slice())
                .map_err(|_| BackupError::Corrupt)?;
            writer.write_all(&ciphertext).map_err(io_error)?;
            let final_ciphertext = encryptor
                .encrypt_last(&[] as &[u8])
                .map_err(|_| BackupError::Corrupt)?;
            writer.write_all(&final_ciphertext).map_err(io_error)?;
            return Ok(());
        }

        let ciphertext = encryptor
            .encrypt_next(&chunk[..length])
            .map_err(|_| BackupError::Corrupt)?;
        writer.write_all(&ciphertext).map_err(io_error)?;
        pending = Some(lookahead[0]);
    }
}

/// Decrypts a backup into a writer as it is read.
///
/// The writer can contain plaintext when this returns an error. Callers must write to a temporary
/// file and delete it if decryption fails.
///
/// # Errors
///
/// Returns an error for an empty passphrase, an invalid header, authentication failure, truncation,
/// or an I/O failure.
pub fn decrypt<R: Read, W: Write>(
    mut reader: R,
    mut writer: W,
    passphrase: &str,
) -> Result<(), BackupError> {
    ensure_passphrase(passphrase)?;
    let header = read_header(&mut reader)?;
    let key = derive_key(passphrase, &header.salt, header.params)?;
    let nonce = stream_nonce(header.nonce_prefix);
    let key_array = key_array(&key);
    let mut decryptor: StreamDecryptor = DecryptorBE32::new(&key_array, &nonce);
    let mut last_probe: StreamDecryptor = DecryptorBE32::new(&key_array, &nonce);
    let mut pending = None;
    let mut first_chunk = true;

    loop {
        let (ciphertext, has_more) = read_ciphertext(&mut reader, &mut pending)?;
        if ciphertext.is_empty() {
            return Err(BackupError::Truncated);
        }
        if has_more {
            let plaintext = decryptor
                .decrypt_next(ciphertext.as_slice())
                .map_err(|_| authentication_error(first_chunk))?;
            last_probe
                .decrypt_next(ciphertext.as_slice())
                .map_err(|_| authentication_error(first_chunk))?;
            writer.write_all(&plaintext).map_err(io_error)?;
            first_chunk = false;
            continue;
        }

        if ciphertext.len() < TAG_SIZE {
            return Err(BackupError::Truncated);
        }
        if decryptor.decrypt_next(ciphertext.as_slice()).is_ok() {
            return Err(BackupError::Truncated);
        }
        let plaintext = last_probe
            .decrypt_last(ciphertext.as_slice())
            .map_err(|_| authentication_error(first_chunk))?;
        writer.write_all(&plaintext).map_err(io_error)?;
        return Ok(());
    }
}

/// Reports whether a byte prefix starts with the backup encryption magic.
#[must_use]
pub fn is_encrypted(prefix: &[u8]) -> bool {
    prefix.starts_with(MAGIC)
}

fn ensure_passphrase(passphrase: &str) -> Result<(), BackupError> {
    if passphrase.is_empty() {
        return Err(BackupError::EmptyPassphrase);
    }
    Ok(())
}

fn validate_params(params: KdfParams) -> Result<(), BackupError> {
    let valid = (1..=MAX_MEMORY_KIB).contains(&params.memory_kib)
        && (1..=MAX_ITERATIONS).contains(&params.iterations)
        && (1..=MAX_PARALLELISM).contains(&params.parallelism)
        && params.memory_kib >= params.parallelism.saturating_mul(8);
    if valid {
        Ok(())
    } else {
        Err(BackupError::UnsupportedFormat)
    }
}

fn derive_key(
    passphrase: &str,
    salt: &[u8; SALT_SIZE],
    params: KdfParams,
) -> Result<Zeroizing<[u8; 32]>, BackupError> {
    let argon_params = Params::new(
        params.memory_kib,
        params.iterations,
        params.parallelism,
        Some(32),
    )
    .map_err(|_| BackupError::UnsupportedFormat)?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut key = Zeroizing::new([0; 32]);
    argon
        .hash_password_into(passphrase.as_bytes(), salt, key.as_mut_slice())
        .map_err(|_| BackupError::UnsupportedFormat)?;
    Ok(key)
}

fn key_array(key: &Zeroizing<[u8; 32]>) -> chacha20poly1305::Key {
    GenericArray::clone_from_slice(key.as_slice())
}

fn stream_nonce(prefix: [u8; NONCE_PREFIX_SIZE]) -> StreamNonceType {
    GenericArray::clone_from_slice(&prefix)
}

fn fill_random(bytes: &mut [u8]) {
    let mut rng = OsRng;
    rng.fill_bytes(bytes);
}

fn write_header<W: Write>(
    writer: &mut W,
    params: KdfParams,
    salt: &[u8; SALT_SIZE],
    nonce_prefix: [u8; NONCE_PREFIX_SIZE],
) -> Result<(), BackupError> {
    writer.write_all(MAGIC).map_err(io_error)?;
    writer.write_all(&[KDF_ID]).map_err(io_error)?;
    writer
        .write_all(&params.memory_kib.to_be_bytes())
        .map_err(io_error)?;
    writer
        .write_all(&params.iterations.to_be_bytes())
        .map_err(io_error)?;
    writer
        .write_all(&params.parallelism.to_be_bytes())
        .map_err(io_error)?;
    writer.write_all(salt).map_err(io_error)?;
    writer.write_all(&nonce_prefix).map_err(io_error)
}

fn read_header<R: Read>(reader: &mut R) -> Result<Header, BackupError> {
    let mut magic = [0; MAGIC.len()];
    read_header_bytes(reader, &mut magic)?;
    if &magic != MAGIC {
        return Err(BackupError::NotABackup);
    }

    let mut rest = [0; HEADER_REST_SIZE];
    read_header_bytes(reader, &mut rest)?;
    let kdf_id = *rest.first().ok_or(BackupError::UnsupportedFormat)?;
    if kdf_id != KDF_ID {
        return Err(BackupError::UnsupportedFormat);
    }
    let params = KdfParams {
        memory_kib: read_u32(rest.get(1..5))?,
        iterations: read_u32(rest.get(5..9))?,
        parallelism: read_u32(rest.get(9..13))?,
    };
    validate_params(params)?;
    let salt = read_array(rest.get(13..29))?;
    let nonce_prefix = read_array(rest.get(29..36))?;
    Ok(Header {
        params,
        salt,
        nonce_prefix,
    })
}

fn read_header_bytes<R: Read>(reader: &mut R, bytes: &mut [u8]) -> Result<(), BackupError> {
    reader.read_exact(bytes).map_err(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            BackupError::UnsupportedFormat
        } else {
            io_error(error)
        }
    })
}

fn read_u32(bytes: Option<&[u8]>) -> Result<u32, BackupError> {
    let bytes = bytes.ok_or(BackupError::UnsupportedFormat)?;
    let array: [u8; 4] = bytes
        .try_into()
        .map_err(|_| BackupError::UnsupportedFormat)?;
    Ok(u32::from_be_bytes(array))
}

fn read_array<const N: usize>(bytes: Option<&[u8]>) -> Result<[u8; N], BackupError> {
    let bytes = bytes.ok_or(BackupError::UnsupportedFormat)?;
    bytes.try_into().map_err(|_| BackupError::UnsupportedFormat)
}

fn fill_chunk<R: Read>(
    reader: &mut R,
    chunk: &mut [u8],
    pending: &mut Option<u8>,
) -> Result<usize, BackupError> {
    let mut length = pending.take().map_or(0, |byte| {
        chunk[0] = byte;
        1
    });
    while length < CHUNK_SIZE {
        let read = reader.read(&mut chunk[length..]).map_err(io_error)?;
        if read == 0 {
            break;
        }
        length += read;
    }
    Ok(length)
}

fn read_ciphertext<R: Read>(
    reader: &mut R,
    pending: &mut Option<u8>,
) -> Result<(Vec<u8>, bool), BackupError> {
    let mut ciphertext = Vec::with_capacity(CIPHERTEXT_CHUNK_SIZE);
    if let Some(byte) = pending.take() {
        ciphertext.push(byte);
    }
    while ciphertext.len() < CIPHERTEXT_CHUNK_SIZE {
        let remaining = CIPHERTEXT_CHUNK_SIZE - ciphertext.len();
        let mut buffer = vec![0; remaining];
        let read = reader.read(&mut buffer).map_err(io_error)?;
        if read == 0 {
            return Ok((ciphertext, false));
        }
        ciphertext.extend_from_slice(&buffer[..read]);
    }

    let mut lookahead = [0; 1];
    let read = reader.read(&mut lookahead).map_err(io_error)?;
    if read == 0 {
        Ok((ciphertext, false))
    } else {
        *pending = Some(lookahead[0]);
        Ok((ciphertext, true))
    }
}

fn authentication_error(first_chunk: bool) -> BackupError {
    if first_chunk {
        BackupError::WrongPassphrase
    } else {
        BackupError::Corrupt
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "I/O adapters provide owned errors to map_err"
)]
fn io_error(error: io::Error) -> BackupError {
    BackupError::Io {
        detail: error.to_string(),
    }
}
