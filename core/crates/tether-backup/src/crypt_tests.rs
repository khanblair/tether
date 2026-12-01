use std::io::Cursor;

use crate::BackupError;
use crate::crypt::{KdfParams, decrypt, encrypt, encrypt_with, is_encrypted};

const CHUNK_SIZE: usize = 65_536;
const MAGIC: &[u8] = b"TBKE1\n";

fn cheap_params() -> KdfParams {
    KdfParams {
        memory_kib: 8,
        iterations: 1,
        parallelism: 1,
    }
}

fn encrypted(input: &[u8]) -> Vec<u8> {
    let mut output = Vec::new();
    encrypt_with(
        Cursor::new(input),
        &mut output,
        "correct horse",
        cheap_params(),
    )
    .expect("cheap test encryption works");
    output
}

fn round_trip(input: &[u8]) {
    let ciphertext = encrypted(input);
    let mut plaintext = Vec::new();
    decrypt(Cursor::new(ciphertext), &mut plaintext, "correct horse")
        .expect("test decryption works");

    assert_eq!(plaintext, input);
}

#[test]
fn round_trips_each_chunk_boundary() {
    for length in [0, 1, 65_535, 65_536, 65_537, CHUNK_SIZE * 3 + 5] {
        round_trip(&vec![0x5a; length]);
    }
}

#[test]
fn encryptions_use_fresh_random_values() {
    let first = encrypted(b"same input");
    let second = encrypted(b"same input");

    assert_ne!(first, second);
}

#[test]
fn wrong_passphrase_fails_on_the_first_chunk() {
    let ciphertext = encrypted(b"secret");
    let result = decrypt(Cursor::new(ciphertext), Vec::new(), "wrong horse");

    assert!(matches!(result, Err(BackupError::WrongPassphrase)));
}

#[test]
fn empty_passphrase_is_rejected() {
    let encrypt_result = encrypt(Cursor::new(b"secret"), Vec::new(), "");
    let decrypt_result = decrypt(Cursor::new(b"not a backup"), Vec::new(), "");

    assert!(matches!(encrypt_result, Err(BackupError::EmptyPassphrase)));
    assert!(matches!(decrypt_result, Err(BackupError::EmptyPassphrase)));
}

#[test]
fn first_chunk_tampering_is_a_wrong_passphrase_error() {
    let mut ciphertext = encrypted(&vec![0x5a; CHUNK_SIZE * 2 + 1]);
    ciphertext[42] ^= 1;

    let result = decrypt(Cursor::new(ciphertext), Vec::new(), "correct horse");

    assert!(matches!(result, Err(BackupError::WrongPassphrase)));
}

#[test]
fn later_chunk_tampering_is_a_corrupt_error() {
    let mut ciphertext = encrypted(&vec![0x5a; CHUNK_SIZE * 3 + 5]);
    let second_chunk = 42 + CHUNK_SIZE + 16;
    ciphertext[second_chunk + 1] ^= 1;

    let result = decrypt(Cursor::new(ciphertext), Vec::new(), "correct horse");

    assert!(matches!(result, Err(BackupError::Corrupt)));
}

#[test]
fn missing_last_chunk_is_truncated() {
    let mut ciphertext = encrypted(&vec![0x5a; CHUNK_SIZE]);
    ciphertext.truncate(ciphertext.len() - 16);

    let result = decrypt(Cursor::new(ciphertext), Vec::new(), "correct horse");

    assert!(matches!(result, Err(BackupError::Truncated)));
}

#[test]
fn swapping_later_chunks_is_corrupt() {
    let ciphertext = encrypted(&vec![0x5a; CHUNK_SIZE * 3 + 5]);
    let header_len = 42;
    let encrypted_chunk_len = CHUNK_SIZE + 16;
    let first = header_len + encrypted_chunk_len;
    let second = first + encrypted_chunk_len;
    let mut swapped = ciphertext.clone();
    let (before_second, after_second) = swapped.split_at_mut(second);
    before_second[first..second].swap_with_slice(&mut after_second[..encrypted_chunk_len]);

    let result = decrypt(Cursor::new(swapped), Vec::new(), "correct horse");

    assert!(matches!(result, Err(BackupError::Corrupt)));
}

#[test]
fn incomplete_header_is_unsupported() {
    let result = decrypt(Cursor::new(MAGIC), Vec::new(), "correct horse");

    assert!(matches!(result, Err(BackupError::UnsupportedFormat)));
}

#[test]
fn header_bounds_are_rejected_before_key_derivation() {
    for (memory_kib, iterations, parallelism) in [
        (262_145_u32, 1_u32, 1_u32),
        (8_u32, 0_u32, 1_u32),
        (8_u32, 1_u32, 9_u32),
    ] {
        let mut input = Vec::from(MAGIC);
        input.push(1);
        input.extend_from_slice(&memory_kib.to_be_bytes());
        input.extend_from_slice(&iterations.to_be_bytes());
        input.extend_from_slice(&parallelism.to_be_bytes());
        input.extend_from_slice(&[0; 23]);

        let result = decrypt(Cursor::new(input), Vec::new(), "correct horse");

        assert!(matches!(result, Err(BackupError::UnsupportedFormat)));
    }
}

#[test]
fn default_parameters_encrypt_in_a_few_seconds() {
    let mut ciphertext = Vec::new();
    encrypt(
        Cursor::new(b"default parameters"),
        &mut ciphertext,
        "correct horse",
    )
    .expect("default encryption works");

    assert!(is_encrypted(&ciphertext));
}

#[test]
fn encrypted_detection_checks_the_magic() {
    let ciphertext = encrypted(b"secret");

    assert!(is_encrypted(&ciphertext));
    assert!(!is_encrypted(b"PK\x03\x04"));
}
