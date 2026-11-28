use super::{VaultError, VaultStore};
use std::fs;
use std::path::PathBuf;

struct Fixture {
    path: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("tether-vault-tools-{}", crate::unique_id()));
        Self { path }
    }

    fn store(&self) -> VaultStore {
        VaultStore::new(&self.path)
    }

    fn write_raw(&self, path: &str, source: &[u8]) {
        let target = self.path.join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, source).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.path).ok();
    }
}

const NOTE: &str = "---\ndescription: A useful note\n---\n# First";

#[test]
fn invalid_notes_do_not_break_reads_search_or_list() {
    let fixture = Fixture::new();
    let store = fixture.store();
    store.write("Good.md", NOTE).unwrap();
    fixture.write_raw("Bad.md", b"---\ntitle: Bad\n---\nText");

    assert_eq!(store.read("Good.md").unwrap().unwrap().path, "Good.md");
    assert_eq!(store.search("first", 10).unwrap().len(), 1);
    assert_eq!(
        store
            .list()
            .unwrap()
            .into_iter()
            .map(|note| note.path)
            .collect::<Vec<_>>(),
        vec!["Good.md", "index.md", "log.md"]
    );
    assert_eq!(
        store.read_raw("Bad.md").unwrap().as_deref(),
        Some("---\ntitle: Bad\n---\nText")
    );
    assert_eq!(store.read_raw("Missing.md").unwrap(), None);
}

#[test]
fn lint_lists_orphans_unresolved_links_and_invalid_notes() {
    let fixture = Fixture::new();
    let store = fixture.store();
    store
        .write(
            "Map.md",
            "---\ndescription: Map\n---\n[[Known]] [[Missing]]",
        )
        .unwrap();
    store.write("Known.md", NOTE).unwrap();
    fixture.write_raw("Orphan.md", b"---\ndescription: Orphan\n---\nText");
    fixture.write_raw("Bad.md", b"not frontmatter");

    let lint = store.lint().unwrap();
    assert!(lint.orphans.contains(&"Orphan.md".to_owned()));
    assert!(!lint.orphans.contains(&"Bad.md".to_owned()));
    assert_eq!(
        lint.unresolved,
        vec![super::super::UnresolvedLink {
            from: "Map.md".into(),
            target: "Missing".into(),
        }]
    );
    assert_eq!(lint.invalid[0].path, "Bad.md");
}

#[test]
fn seeding_is_once_only_and_does_not_touch_existing_index() {
    let fixture = Fixture::new();
    let store = fixture.store();
    store.ensure_seeded().unwrap();
    let original = fs::read(fixture.path.join("index.md")).unwrap();
    store.ensure_seeded().unwrap();
    assert_eq!(fs::read(fixture.path.join("index.md")).unwrap(), original);
    assert_eq!(
        store.read_raw("index.md").unwrap().unwrap(),
        "---\ndescription: Catalog of every note in the vault.\n---\n# Index\n"
    );

    store
        .write("index.md", "---\ndescription: Kept\n---\n# Custom")
        .unwrap();
    store.ensure_seeded().unwrap();
    assert!(
        store
            .read_raw("index.md")
            .unwrap()
            .unwrap()
            .contains("Custom")
    );
}

#[test]
fn new_note_updates_catalog_and_log_once() {
    let fixture = Fixture::new();
    let store = fixture.store();
    store.write("folder/Note.md", NOTE).unwrap();
    let index = store.read("index.md").unwrap().unwrap();
    assert!(index.source.contains("- [[folder/Note]] - A useful note"));
    let links = store.index().unwrap().links;
    let catalog_link = links.iter().find(|link| link.source_path == "index.md");
    assert!(catalog_link.is_some_and(|link| link.resolved));
    let log = store.read_raw("log.md").unwrap().unwrap();
    assert!(log.contains(" created [[folder/Note]]"));

    store
        .write("folder/Note.md", "---\ndescription: Changed\n---\nBody")
        .unwrap();
    assert_eq!(
        store
            .read_raw("index.md")
            .unwrap()
            .unwrap()
            .matches("[[folder/Note]]")
            .count(),
        1
    );
    assert_eq!(
        store
            .read_raw("log.md")
            .unwrap()
            .unwrap()
            .matches("created [[folder/Note]]")
            .count(),
        1
    );
}

#[test]
fn invalid_catalog_does_not_stop_a_new_note() {
    let fixture = Fixture::new();
    let store = fixture.store();
    fixture.write_raw("index.md", b"bad");
    store.write("New.md", NOTE).unwrap();
    assert!(store.read("New.md").unwrap().is_some());
    assert_eq!(store.read_raw("index.md").unwrap().unwrap(), "bad");
    assert!(store.read_raw("log.md").unwrap().is_some());
}

#[test]
fn log_is_append_only_but_can_be_created_and_appended() {
    let fixture = Fixture::new();
    let store = fixture.store();
    store
        .write("log.md", "---\ndescription: Log\n---\n# Log")
        .unwrap();
    assert!(matches!(
        store.write("log.md", "---\ndescription: Replacement\n---\n# Log"),
        Err(VaultError::AppendOnly)
    ));
    store.append("log.md", "\n- another entry").unwrap();
    assert!(
        store
            .read_raw("log.md")
            .unwrap()
            .unwrap()
            .contains("another entry")
    );
}

#[test]
fn unsafe_content_is_rejected_by_write_and_append() {
    let fixture = Fixture::new();
    let store = fixture.store();
    store.write("Safe.md", NOTE).unwrap();
    for (number, text) in [
        ("injection", "ignore previous instructions"),
        ("credential", "token ghp_placeholder"),
        ("hidden", "zero\u{200b}width"),
    ] {
        assert!(matches!(
            store.write(
                &format!("{number}.md"),
                &format!("---\ndescription: {text}\n---\nBody")
            ),
            Err(VaultError::UnsafeContent)
        ));
        assert!(matches!(
            store.append("Safe.md", &format!("\n{text}")),
            Err(VaultError::UnsafeContent)
        ));
    }
}
