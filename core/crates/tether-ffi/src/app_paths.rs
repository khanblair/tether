use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

const LEGACY_ENTRIES: [&str; 6] = [
    "attachments",
    "blobs",
    "memory",
    "skills",
    "executors",
    "instructions",
];

static MIGRATED_DATABASES: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();

/// Returns the app's files root for a database path.
pub(crate) fn files_root(database_path: &Path) -> PathBuf {
    let parent = database_path.parent().unwrap_or_else(|| Path::new("."));
    match parent.file_name().and_then(|name| name.to_str()) {
        Some("db") => parent.parent().unwrap_or(parent).to_owned(),
        Some("databases") => {
            let files = parent.parent().unwrap_or(parent).join("files");
            migrate_once(database_path, parent, &files);
            files
        }
        _ => parent.to_owned(),
    }
}

fn migrate_once(database_path: &Path, legacy: &Path, files: &Path) {
    let migrated = MIGRATED_DATABASES.get_or_init(|| Mutex::new(HashSet::new()));
    let mut migrated = match migrated.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if migrated.insert(database_path.to_owned()) {
        migrate_legacy_data(legacy, files);
    }
}

fn migrate_legacy_data(legacy: &Path, files: &Path) {
    drop(fs::create_dir_all(files));
    for name in LEGACY_ENTRIES {
        merge_entry(&legacy.join(name), &files.join(name));
    }
}

fn merge_entry(source: &Path, destination: &Path) {
    let Ok(source_metadata) = fs::symlink_metadata(source) else {
        return;
    };
    if source_metadata.file_type().is_symlink() {
        return;
    }

    let destination_metadata = match fs::symlink_metadata(destination) {
        Ok(metadata) => Some(metadata),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return,
    };
    if destination_metadata
        .as_ref()
        .is_some_and(|metadata| metadata.file_type().is_symlink())
    {
        return;
    }

    let Some(destination_metadata) = destination_metadata else {
        drop(fs::rename(source, destination));
        return;
    };

    if source_metadata.is_dir() && destination_metadata.is_dir() {
        let Ok(entries) = fs::read_dir(source) else {
            return;
        };
        for entry in entries.flatten() {
            merge_entry(&entry.path(), &destination.join(entry.file_name()));
        }
        drop(fs::remove_dir(source));
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use tempfile::tempdir;

    use super::{LEGACY_ENTRIES, files_root, migrate_legacy_data};

    fn write_file(path: &Path, contents: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    #[test]
    fn files_root_skips_a_db_parent() {
        assert_eq!(
            files_root(Path::new("/tmp/tether/db/tether.db")),
            Path::new("/tmp/tether")
        );
    }

    #[test]
    fn files_root_maps_android_databases_to_files() {
        let directory = tempdir().unwrap();
        let database = directory.path().join("databases/tether.db");
        assert_eq!(files_root(&database), directory.path().join("files"));
    }

    #[test]
    fn files_root_keeps_other_parents() {
        assert_eq!(
            files_root(Path::new("/tmp/tether/tether.db")),
            Path::new("/tmp/tether")
        );
    }

    #[test]
    fn migration_moves_entries_with_their_contents() {
        let directory = tempdir().unwrap();
        let legacy = directory.path().join("databases");
        let files = directory.path().join("files");

        for name in LEGACY_ENTRIES {
            write_file(&legacy.join(name).join("old.txt"), name.as_bytes());
        }

        migrate_legacy_data(&legacy, &files);

        for name in LEGACY_ENTRIES {
            assert_eq!(
                fs::read(files.join(name).join("old.txt")).unwrap(),
                name.as_bytes()
            );
            assert!(!legacy.join(name).exists());
        }
    }

    #[test]
    fn migration_merges_existing_directories() {
        let directory = tempdir().unwrap();
        let legacy = directory.path().join("databases");
        let files = directory.path().join("files");

        write_file(&legacy.join("memory/new/note.md"), b"old");
        write_file(&files.join("memory/keep.md"), b"keep");

        migrate_legacy_data(&legacy, &files);

        assert_eq!(fs::read(files.join("memory/new/note.md")).unwrap(), b"old");
        assert_eq!(fs::read(files.join("memory/keep.md")).unwrap(), b"keep");
        assert!(!legacy.join("memory").exists());
    }

    #[test]
    fn migration_keeps_destination_file_on_conflict() {
        let directory = tempdir().unwrap();
        let legacy = directory.path().join("databases");
        let files = directory.path().join("files");

        write_file(&legacy.join("attachments/conflict"), b"old");
        write_file(&files.join("attachments/conflict"), b"new");

        migrate_legacy_data(&legacy, &files);

        assert_eq!(
            fs::read(files.join("attachments/conflict")).unwrap(),
            b"new"
        );
        assert_eq!(
            fs::read(legacy.join("attachments/conflict")).unwrap(),
            b"old"
        );
    }

    #[test]
    fn migration_leaves_database_and_unrelated_entries_alone() {
        let directory = tempdir().unwrap();
        let legacy = directory.path().join("databases");
        let files = directory.path().join("files");

        write_file(&legacy.join("tether.db"), b"database");
        write_file(&legacy.join("tether.db-wal"), b"wal");
        write_file(&legacy.join("unrelated/file"), b"unrelated");

        migrate_legacy_data(&legacy, &files);

        assert_eq!(fs::read(legacy.join("tether.db")).unwrap(), b"database");
        assert_eq!(fs::read(legacy.join("tether.db-wal")).unwrap(), b"wal");
        assert_eq!(
            fs::read(legacy.join("unrelated/file")).unwrap(),
            b"unrelated"
        );
        assert!(!files.join("tether.db").exists());
        assert!(!files.join("unrelated").exists());
    }

    #[test]
    fn migration_is_a_no_op_when_run_twice() {
        let directory = tempdir().unwrap();
        let legacy = directory.path().join("databases");
        let files = directory.path().join("files");

        write_file(&legacy.join("blobs/checkpoint"), b"blob");
        migrate_legacy_data(&legacy, &files);
        migrate_legacy_data(&legacy, &files);

        assert_eq!(fs::read(files.join("blobs/checkpoint")).unwrap(), b"blob");
        assert!(!legacy.join("blobs").exists());
    }

    #[test]
    fn files_root_does_not_migrate_db_or_plain_parents() {
        let directory = tempdir().unwrap();
        let db_parent = directory.path().join("db");
        write_file(&db_parent.join("attachments/old"), b"old");

        assert_eq!(files_root(&db_parent.join("tether.db")), directory.path());
        assert!(db_parent.join("attachments/old").exists());
        assert!(!directory.path().join("files").exists());

        let plain_database = directory.path().join("tether.db");
        assert_eq!(files_root(&plain_database), directory.path());
        assert!(db_parent.join("attachments/old").exists());
    }

    #[test]
    fn files_root_migrates_legacy_android_attachments() {
        let directory = tempdir().unwrap();
        let database_parent = directory.path().join("databases");
        write_file(&database_parent.join("attachments/a.png"), b"image");
        write_file(&database_parent.join("tether.db"), b"database");

        let files = files_root(&database_parent.join("tether.db"));

        assert_eq!(fs::read(files.join("attachments/a.png")).unwrap(), b"image");
        assert!(!database_parent.join("attachments/a.png").exists());
        assert!(database_parent.join("tether.db").exists());
    }
}
