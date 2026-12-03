use std::fs;
use std::path::Path;

use tether_store::{BlobStore, Store};
use tether_types::{MessagePart, Role, SessionId, ToolCallId};

use super::{ToolLoopContext, append_tool_result};
use tokio_util::sync::CancellationToken;

/// Creates the database file with one project and one session row.
fn seed_database(database: &Path) {
    drop(Store::open(database).unwrap());
    rusqlite::Connection::open(database)
        .unwrap()
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);",
        )
        .unwrap();
}

/// Returns 200 KiB of printable text that depends on `number`.
fn large_text(number: i32) -> String {
    let mut state = u64::try_from(number).unwrap() + 1;
    let bytes: Vec<u8> = (0..200 * 1024)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            32 + (u8::try_from(state & 0xff).unwrap() % 95)
        })
        .collect();
    String::from_utf8(bytes).unwrap()
}

/// Appends fifty large results and returns the full text of the first one.
fn append_fifty_results(context: &mut ToolLoopContext<'_>) -> String {
    let mut expected_first = String::new();
    for number in 0..50 {
        let full = large_text(number);
        if number == 0 {
            expected_first = full.clone();
        }
        append_tool_result(
            context,
            &mut tether_providers::ChatRequest {
                model_id: "m".into(),
                system: String::new(),
                messages: Vec::new(),
                tools: Vec::new(),
                max_output_tokens: 1,
                reasoning: None,
            },
            &ToolCallId::new(format!("call-{number}")),
            false,
            &full,
        )
        .unwrap();
    }
    expected_first
}

/// Adds up the size of every file under the blob store root.
fn blob_bytes(blob_root: &Path) -> u64 {
    fs::read_dir(blob_root)
        .unwrap()
        .flatten()
        .flat_map(|prefix| fs::read_dir(prefix.path()).unwrap().flatten())
        .filter_map(|entry| fs::metadata(entry.path()).ok().map(|meta| meta.len()))
        .sum()
}

#[test]
fn fifty_large_tool_results_keep_the_database_small_and_the_blobs_full() {
    let root = tempfile::tempdir().unwrap();
    let database = root.path().join("tether.db");
    seed_database(&database);
    let mut store = Store::open(&database).unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    let session = SessionId::new("s");
    let approver = |_: &str, _: &str| true;
    let mode = || tether_types::PermissionMode::Ask;
    let mut context = ToolLoopContext {
        session_id: &session,
        store: &mut store,
        blobs: &blobs,
        cancel: CancellationToken::new(),
        approver: &approver,
        mode: &mode,
        sink: None,
    };
    let expected_first = append_fifty_results(&mut context);
    drop(context);
    let database_bytes = fs::metadata(&database).unwrap().len();
    let blob_total = blob_bytes(&root.path().join("blobs"));
    println!("tool result database bytes: {database_bytes}, blob bytes: {blob_total}");
    assert!(
        database_bytes < 1_000_000,
        "database grew to {database_bytes}"
    );
    assert!(blob_total > 8_000_000, "blobs only use {blob_total} bytes");
    let message = store.messages(&session).unwrap().remove(0);
    let MessagePart::ToolResult {
        text,
        result_ref: Some(hash),
        ..
    } = &message.parts[0]
    else {
        panic!("large result was not offloaded");
    };
    assert!(text.contains("bytes elided, full output stored:"));
    assert_eq!(blobs.get(hash).unwrap(), expected_first.as_bytes());
    assert!(matches!(message.role, Role::Tool));
}
