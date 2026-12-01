use tether_types::ProjectId;

use crate::{ProjectStorage, Store, StoreError};

fn store_with_project() -> Store {
    let store = Store::open_in_memory().unwrap();
    store
        .conn
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'project', 'project', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s1', 'p', 'openai', 'm', 'ask', 'idle', 1, 1),
                    ('s2', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);
             INSERT INTO messages (id, session_id, role, seq, created_at)
             VALUES ('m1', 's1', 'user', 0, 1), ('m2', 's2', 'assistant', 0, 1);
             INSERT INTO message_parts (id, message_id, seq, kind, body_json)
             VALUES ('part1', 'm1', 0, 'text', '\"one\"'), ('part2', 'm2', 0, 'text', '\"two\"');
             INSERT INTO checkpoints (id, session_id, created_at) VALUES ('c1', 's1', 1), ('c2', 's2', 1);
             INSERT INTO checkpoint_files (checkpoint_id, path, blob_hash, existed)
             VALUES ('c1', 'a', '0000000000000000000000000000000000000000000000000000000000000000', 1),
                    ('c2', 'b', '1111111111111111111111111111111111111111111111111111111111111111', 1);
             INSERT INTO approvals (id, session_id, tool_call_id, tool, target, decision, decided_at, via)
             VALUES ('approval', 's1', 'call', 'edit', 'a', 'allow', 1, 'app');
             INSERT INTO permission_rules (id, project_id, tool, pattern, created_at)
             VALUES ('rule', 'p', 'edit', 'a', 1);
             INSERT INTO session_prompt_snapshot (session_id, memory_block, vault_block, created_at)
             VALUES ('s1', '', '', 1);
             INSERT INTO session_todos (session_id, position, text, status, updated_at)
             VALUES ('s1', 0, 'todo', 'pending', 1);
             INSERT INTO project_trust (project_id, trusted_at) VALUES ('p', 1);
             INSERT INTO project_network (project_id, allowed, updated_at) VALUES ('p', 1, 1);
             INSERT INTO session_budget_overrides (session_id, limit_micros)
             VALUES ('s1', 10000);
             INSERT INTO compactions (id, session_id, summary_message_id, first_message_id, last_message_id, tokens_before, tokens_after, created_at)
             VALUES ('compact', 's1', 'm1', 'm1', 'm1', 10, 5, 1);
             INSERT INTO skill_changes (id, session_id, tool_call_id, action, name, diff, created_at)
             VALUES ('change', 's1', 'call', 'create', 'skill', 'diff', 1);",
        )
        .unwrap();
    store
}

fn count(store: &Store, table: &str) -> i64 {
    store
        .conn
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
}

#[test]
fn deleting_a_project_cascades_all_project_data_in_one_operation() {
    let mut store = store_with_project();
    store.delete_project_data(&ProjectId::new("p")).unwrap();
    for table in [
        "projects",
        "sessions",
        "messages",
        "message_parts",
        "checkpoints",
        "checkpoint_files",
        "approvals",
        "permission_rules",
        "session_prompt_snapshot",
        "session_todos",
        "project_trust",
        "project_network",
        "session_budget_overrides",
        "compactions",
        "skill_changes",
        "message_fts",
    ] {
        assert_eq!(count(&store, table), 0, "{table}");
    }
}

#[test]
fn a_running_session_blocks_project_deletion_without_changes() {
    let mut store = store_with_project();
    store
        .conn
        .execute(
            "UPDATE sessions SET status = 'streaming' WHERE id = 's1'",
            [],
        )
        .unwrap();
    let error = store.delete_project_data(&ProjectId::new("p")).unwrap_err();
    assert!(matches!(error, StoreError::ProjectBusy));
    assert_eq!(count(&store, "projects"), 1);
    assert_eq!(count(&store, "sessions"), 2);
    assert_eq!(count(&store, "message_parts"), 2);
}

#[test]
fn deleting_an_unknown_project_reports_missing_project() {
    let mut store = Store::open_in_memory().unwrap();
    assert!(matches!(
        store.delete_project_data(&ProjectId::new("missing")),
        Err(StoreError::MissingProject)
    ));
}

#[test]
fn project_storage_counts_sessions_and_message_part_json_lengths() {
    let store = store_with_project();
    store
        .conn
        .execute(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('empty', 'empty', 'empty', 1)",
            [],
        )
        .unwrap();
    let mut storage = store.project_storage().unwrap();
    storage.sort_by(|left, right| left.project_id.cmp(&right.project_id));
    assert_eq!(
        storage,
        vec![
            ProjectStorage {
                project_id: ProjectId::new("empty"),
                session_count: 0,
                history_bytes: 0,
            },
            ProjectStorage {
                project_id: ProjectId::new("p"),
                session_count: 2,
                history_bytes: 10,
            },
        ]
    );
}

#[test]
fn project_has_running_session_checks_all_running_statuses() {
    let store = store_with_project();
    for status in [
        "requesting",
        "streaming",
        "checking_tool",
        "running_tool",
        "awaiting_approval",
    ] {
        store
            .conn
            .execute("UPDATE sessions SET status = ?1 WHERE id = 's1'", [status])
            .unwrap();
        assert!(
            store
                .project_has_running_session(&ProjectId::new("p"))
                .unwrap()
        );
    }
    store
        .conn
        .execute("UPDATE sessions SET status = 'idle' WHERE id = 's1'", [])
        .unwrap();
    assert!(
        !store
            .project_has_running_session(&ProjectId::new("p"))
            .unwrap()
    );
}
