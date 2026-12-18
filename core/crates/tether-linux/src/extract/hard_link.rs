//! Hard links in a root filesystem archive.

use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use tar::Entry;
use tokio_util::sync::CancellationToken;

use super::{
    ExtractContext, archive_error, refuse_symlink, safe_entry_path, update_total,
    validate_link_name,
};
use crate::LinuxError;
use crate::error::io_error;
use flate2::read::GzDecoder;
use std::fs::File;

type LinkFn = fn(&Path, &Path) -> io::Result<()>;

pub(super) fn create_hard_link(
    entry: &mut Entry<'_, GzDecoder<File>>,
    target: &Path,
    context: &mut ExtractContext<'_>,
    cancel: &CancellationToken,
) -> Result<(), LinuxError> {
    create_hard_link_with(entry, target, context, cancel, |source, target| {
        fs::hard_link(source, target)
    })
}

fn create_hard_link_with(
    entry: &mut Entry<'_, GzDecoder<File>>,
    target: &Path,
    context: &mut ExtractContext<'_>,
    cancel: &CancellationToken,
    link: LinkFn,
) -> Result<(), LinuxError> {
    let link_name = entry
        .link_name()
        .map_err(|_| archive_error("read hard link"))?
        .ok_or_else(|| archive_error("missing hard link target"))?;
    validate_link_name(&link_name)?;
    let name = safe_entry_path(link_name.as_os_str().as_bytes())?;
    let source = context
        .hard_links
        .get(&name)
        .ok_or_else(|| archive_error("hard link target was not extracted"))?;
    refuse_symlink(target)?;
    if link(source, target).is_err() {
        // A copy writes new bytes, so it counts against the extraction limit like a file.
        if cancel.is_cancelled() {
            return Err(LinuxError::Cancelled);
        }
        let size = fs::metadata(source)
            .map_err(|_| io_error("copy hard link"))?
            .len();
        let mut limits = Some((&mut context.total_bytes, context.max_bytes));
        update_total(&mut limits, size)?;
        fs::copy(source, target).map_err(|_| io_error("copy hard link"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ExtractContext, create_hard_link_with};
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use std::fs::{self, File};
    use std::io;
    use std::path::Path;
    use tar::{Archive, Builder, Header};
    use tempfile::tempdir;
    use tokio_util::sync::CancellationToken;

    fn failing_link(_: &Path, _: &Path) -> io::Result<()> {
        Err(io::Error::other("forced hard link failure"))
    }

    fn archive_with_link(path: &Path) {
        let encoder = GzEncoder::new(File::create(path).unwrap(), Compression::default());
        let mut builder = Builder::new(encoder);
        let mut header = Header::new_gnu();
        header.set_path("source").unwrap();
        header.set_size(4);
        header.set_cksum();
        builder.append(&header, &b"data"[..]).unwrap();
        let mut link_header = Header::new_gnu();
        link_header.set_size(0);
        builder
            .append_link(&mut link_header, "link", "source")
            .unwrap();
        builder.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn hard_link_copy_counts_bytes_against_the_extraction_budget() {
        let directory = tempdir().unwrap();
        let archive_path = directory.path().join("links.tar.gz");
        archive_with_link(&archive_path);
        let destination = directory.path().join("root");
        fs::create_dir(&destination).unwrap();
        let source = destination.join("source");
        fs::write(&source, b"data").unwrap();
        let mut context = ExtractContext::new(&destination, 3);
        context.hard_links.insert("source".into(), source);
        let decoder = flate2::read::GzDecoder::new(File::open(archive_path).unwrap());
        let mut archive = Archive::new(decoder);
        let mut entries = archive.entries().unwrap();
        let _source_entry = entries.next().unwrap().unwrap();
        let mut link_entry = entries.next().unwrap().unwrap();

        let result = create_hard_link_with(
            &mut link_entry,
            &destination.join("link"),
            &mut context,
            &CancellationToken::new(),
            failing_link,
        );

        assert!(matches!(
            result,
            Err(crate::LinuxError::Archive(message))
                if message == "extracted size limit exceeded"
        ));
        assert_eq!(context.total_bytes, 4);
        assert!(!destination.join("link").exists());
    }
}
