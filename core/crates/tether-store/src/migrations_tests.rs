use std::path::Path;

use rusqlite::Connection;

use crate::Store;
use crate::migrations::{MIGRATIONS, apply, current_version, latest};

#[test]
fn migration_eighteen_adds_pruned_and_keeps_existing_rows_live() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tether.db");
    {
        let mut conn = Connection::open(&path).unwrap();
        apply(&mut conn, &MIGRATIONS[..17]).unwrap();
        conn.execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);
             INSERT INTO checkpoints (id, session_id, created_at) VALUES ('c', 's', 1);
             INSERT INTO checkpoint_files (checkpoint_id, path, blob_hash, existed)
             VALUES ('c', 'file', '0000000000000000000000000000000000000000000000000000000000000000', 1);",
        )
        .unwrap();
        assert_eq!(apply(&mut conn, MIGRATIONS).unwrap(), latest(MIGRATIONS));
    }

    let store = Store::open(&path).unwrap();
    let checkpoint = store.load_checkpoint("c").unwrap().unwrap();
    assert!(!checkpoint.files[0].pruned);
    let pruned: bool = store
        .conn
        .query_row("SELECT pruned FROM checkpoint_files", [], |row| row.get(0))
        .unwrap();
    assert!(!pruned);
    let columns: i64 = store
        .conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('checkpoint_files') WHERE name = 'pruned'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(columns, 1);
}

#[test]
fn migration_nineteen_keeps_existing_project_archives_empty() {
    let mut connection = Connection::open_in_memory().unwrap();
    apply(&mut connection, &MIGRATIONS[..18]).unwrap();
    connection
        .execute(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1)",
            [],
        )
        .unwrap();
    apply(&mut connection, MIGRATIONS).unwrap();
    let archive: (Option<i64>, Option<String>, Option<String>, Option<i64>) = connection
        .query_row(
            "SELECT archived_at, archive_name, archive_sha256, archive_bytes
             FROM projects WHERE id = 'p'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(archive, (None, None, None, None));
}

#[test]
fn a_fresh_database_has_the_pruned_column_and_newer_databases_are_refused() {
    let store = Store::open_in_memory().unwrap();
    let column: String = store
        .conn
        .query_row(
            "SELECT name FROM pragma_table_info('checkpoint_files') WHERE name = 'pruned'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(column, "pruned");

    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "user_version", latest(MIGRATIONS) + 1)
        .unwrap();
    let error = apply(&mut conn, MIGRATIONS).unwrap_err();
    assert!(matches!(error, crate::StoreError::TooNew { .. }));
}

#[test]
fn migration_test_paths_are_real() {
    assert!(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("migrations")
            .exists()
    );
}

#[test]
fn migration_twenty_three_preserves_existing_http_servers() {
    let mut connection = Connection::open_in_memory().unwrap();
    apply(&mut connection, &MIGRATIONS[..22]).unwrap();
    connection
        .execute(
            "INSERT INTO mcp_servers (id, name, url, enabled, created_at)
             VALUES ('legacy', 'docs', 'https://example.test/mcp', 1, 7)",
            [],
        )
        .unwrap();

    assert_eq!(
        apply(&mut connection, MIGRATIONS).unwrap(),
        latest(MIGRATIONS)
    );
    let row: (String, String, Option<String>, Option<String>) = connection
        .query_row(
            "SELECT transport, url, command, args_json FROM mcp_servers WHERE id = 'legacy'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        row,
        ("http".into(), "https://example.test/mcp".into(), None, None)
    );
    let env_table: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'mcp_server_env'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(env_table, 1);
}

#[test]
fn migration_twenty_seven_keeps_existing_projects_as_projects() {
    let mut connection = Connection::open_in_memory().unwrap();
    apply(&mut connection, &MIGRATIONS[..26]).unwrap();
    connection
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);",
        )
        .unwrap();
    assert_eq!(apply(&mut connection, MIGRATIONS).unwrap(), 30);
    assert_eq!(current_version(&connection).unwrap(), 30);
    let kind: String = connection
        .query_row("SELECT kind FROM projects WHERE id = 'p'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(kind, "project");
    let sessions: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sessions WHERE project_id = 'p'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(sessions, 1);
}

#[test]
fn migration_twenty_eight_keeps_existing_sessions_as_user_sessions() {
    let mut connection = rusqlite::Connection::open_in_memory().unwrap();
    apply(&mut connection, &MIGRATIONS[..27]).unwrap();
    connection
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);",
        )
        .unwrap();

    assert_eq!(apply(&mut connection, MIGRATIONS).unwrap(), 30);
    let origin: String = connection
        .query_row("SELECT origin FROM sessions WHERE id = 's'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(origin, "user");
}

#[test]
fn migration_twenty_nine_defaults_existing_sessions_to_no_saved_bypass() {
    let mut connection = rusqlite::Connection::open_in_memory().unwrap();
    apply(&mut connection, &MIGRATIONS[..28]).unwrap();
    connection
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);",
        )
        .unwrap();

    assert_eq!(apply(&mut connection, MIGRATIONS).unwrap(), 30);
    assert_eq!(current_version(&connection).unwrap(), 30);
    let bypass: bool = connection
        .query_row("SELECT bypass FROM sessions WHERE id = 's'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert!(!bypass);
}

#[test]
fn migration_thirty_rebuilds_message_fts_with_message_part_rowids() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tether.db");
    build_database_before_message_part_rebuild(&path);

    let store = Store::open(&path).unwrap();
    insert_and_check_rebuilt_message_fts(&store);
}

fn build_database_before_message_part_rebuild(path: &Path) {
    let mut connection = Connection::open(path).unwrap();
    apply(&mut connection, &MIGRATIONS[..21]).unwrap();
    connection
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);
             INSERT INTO messages (id, session_id, role, seq, created_at)
             VALUES ('m', 's', 'user', 0, 1);
             INSERT INTO message_parts (id, message_id, seq, kind, body_json)
             VALUES ('part-1', 'm', 0, 'text', '{\"kind\":\"text\",\"text\":\"first legacy text\"}');
             INSERT INTO message_parts (id, message_id, seq, kind, body_json)
             VALUES ('part-2', 'm', 1, 'text', '{\"kind\":\"text\",\"text\":\"second legacy text\"}');
             INSERT INTO message_parts (id, message_id, seq, kind, body_json)
             VALUES ('part-3', 'm', 2, 'text', '{\"kind\":\"text\",\"text\":\"third legacy text\"}');
             DELETE FROM message_parts WHERE id = 'part-1';",
        )
        .unwrap();
    assert_eq!(
        apply(&mut connection, MIGRATIONS).unwrap(),
        latest(MIGRATIONS)
    );
}

fn insert_and_check_rebuilt_message_fts(store: &Store) {
    store
        .conn
        .execute(
            "INSERT INTO message_parts (id, message_id, seq, kind, body_json)
             VALUES ('part-4', 'm', 3, 'text', ?1)",
            [r#"{"kind":"text","text":"new legacy text"}"#],
        )
        .unwrap();
    let hits = store.session_search("legacy text", 10).unwrap();
    assert_eq!(hits.len(), 3);
    assert!(hits.iter().any(|hit| hit.text == "second legacy text"));
    assert!(hits.iter().any(|hit| hit.text == "third legacy text"));
    assert!(hits.iter().any(|hit| hit.text == "new legacy text"));

    store
        .conn
        .execute("DELETE FROM message_parts WHERE id = 'part-2'", [])
        .unwrap();
    let remaining: i64 = store
        .conn
        .query_row(
            "SELECT COUNT(*) FROM message_fts WHERE message_id = 'm'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(remaining, 2);
    assert_eq!(
        store
            .session_search("second legacy text", 10)
            .unwrap()
            .len(),
        0
    );
}
