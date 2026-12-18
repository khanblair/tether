//! Bounded copy of one backup entry: the declared size, the cumulative cap, and the hash.

use std::io::{self, Read, Write};

use sha2::{Digest, Sha256};
use zip::read::ZipFile;

use crate::BackupError;
use crate::manifest::BackupManifest;
use crate::read::{corrupt, io_error, zip_io_error};

const READ_CHUNK_SIZE: usize = 65_536;
#[cfg(test)]
pub(crate) const MAX_EXTRACTED_BYTES: u64 = 1_024;
#[cfg(not(test))]
pub(crate) const MAX_EXTRACTED_BYTES: u64 = 4 * 1024 * 1024 * 1024;

pub(crate) struct ExtractionBudget {
    pub(crate) used_bytes: u64,
    limit: u64,
}

impl ExtractionBudget {
    pub(crate) fn new(limit: u64) -> Self {
        Self {
            used_bytes: 0,
            limit,
        }
    }

    fn remaining(&self) -> u64 {
        self.limit.saturating_sub(self.used_bytes)
    }
}

pub(crate) fn hash_entry<R: Read + ?Sized>(
    entry: &mut ZipFile<'_, R>,
    expected_bytes: u64,
    budget: &mut ExtractionBudget,
) -> Result<(u64, String), BackupError> {
    let mut sink = io::sink();
    copy_entry(entry, expected_bytes, &mut sink, budget)
}

pub(crate) fn copy_entry<R: Read + ?Sized, W: Write>(
    entry: &mut ZipFile<'_, R>,
    expected_bytes: u64,
    output: &mut W,
    budget: &mut ExtractionBudget,
) -> Result<(u64, String), BackupError> {
    if entry.size() > expected_bytes {
        return Err(corrupt("zip entry is larger than the manifest declares"));
    }
    let mut remaining = expected_bytes;
    let mut bytes: u64 = 0;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; READ_CHUNK_SIZE];
    while remaining > 0 {
        let allowed = remaining
            .min(READ_CHUNK_SIZE as u64)
            .min(budget.remaining());
        if allowed == 0 {
            return Err(corrupt("backup extraction exceeds the size limit"));
        }
        let wanted =
            usize::try_from(allowed).map_err(|_| corrupt("backup entry size is too large"))?;
        let read = entry.read(&mut buffer[..wanted]).map_err(zip_io_error)?;
        if read == 0 {
            break;
        }
        output.write_all(&buffer[..read]).map_err(io_error)?;
        hash.update(&buffer[..read]);
        let read_bytes =
            u64::try_from(read).map_err(|_| corrupt("backup entry size is too large"))?;
        bytes = bytes
            .checked_add(read_bytes)
            .ok_or_else(|| corrupt("backup entry size is too large"))?;
        budget.used_bytes = budget
            .used_bytes
            .checked_add(read_bytes)
            .ok_or_else(|| corrupt("backup extraction exceeds the size limit"))?;
        remaining -= read_bytes;
    }
    let mut extra = [0; 1];
    if entry.read(&mut extra).map_err(zip_io_error)? != 0 {
        return Err(corrupt("zip entry contains more bytes than declared"));
    }
    Ok((
        bytes,
        crate::create_support::digest_hex(hash.finalize().as_ref()),
    ))
}

pub(crate) fn validate_manifest_size(
    manifest: &BackupManifest,
    max_bytes: u64,
) -> Result<(), BackupError> {
    let total = manifest
        .files
        .iter()
        .try_fold(0_u64, |total, file| total.checked_add(file.bytes))
        .ok_or_else(|| corrupt("backup manifest size is too large"))?;
    if total > max_bytes {
        return Err(corrupt("backup manifest size is too large"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ExtractionBudget, MAX_EXTRACTED_BYTES, copy_entry};
    use std::fs::File;
    use std::io::{self, Write};
    use zip::ZipArchive;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    struct CountingWriter {
        bytes: usize,
    }

    impl Write for CountingWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.bytes += bytes.len();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn rejects_an_oversized_entry_before_writing() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("entry.zip");
        let mut writer = ZipWriter::new(File::create(&path).unwrap());
        writer
            .start_file("memory/file", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"too large").unwrap();
        writer.finish().unwrap();

        let mut archive = ZipArchive::new(File::open(path).unwrap()).unwrap();
        let mut entry = archive.by_index(0).unwrap();
        let mut output = CountingWriter { bytes: 0 };
        let mut budget = ExtractionBudget::new(MAX_EXTRACTED_BYTES);

        assert!(copy_entry(&mut entry, 1, &mut output, &mut budget).is_err());
        assert_eq!(output.bytes, 0);
    }
}
