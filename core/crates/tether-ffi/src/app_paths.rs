use std::path::{Path, PathBuf};

/// Returns the app's files root for a database path.
pub(crate) fn files_root(database_path: &Path) -> PathBuf {
    let parent = database_path.parent().unwrap_or_else(|| Path::new("."));
    match parent.file_name().and_then(|name| name.to_str()) {
        Some("db") => parent.parent().unwrap_or(parent).to_owned(),
        Some("databases") => parent.parent().unwrap_or(parent).join("files"),
        _ => parent.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::files_root;

    #[test]
    fn files_root_skips_a_db_parent() {
        assert_eq!(
            files_root(Path::new("/tmp/tether/db/tether.db")),
            Path::new("/tmp/tether")
        );
    }

    #[test]
    fn files_root_maps_android_databases_to_files() {
        assert_eq!(
            files_root(Path::new("/tmp/tether/databases/tether.db")),
            Path::new("/tmp/tether/files")
        );
    }

    #[test]
    fn files_root_keeps_other_parents() {
        assert_eq!(
            files_root(Path::new("/tmp/tether/tether.db")),
            Path::new("/tmp/tether")
        );
    }
}
