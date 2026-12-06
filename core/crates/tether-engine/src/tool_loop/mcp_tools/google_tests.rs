use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use tether_connectors::{DriveFile, DriveKind, DriveWriteResult, GoogleError, SheetsReadResult};
use tether_secrets::{Redactor, Secret};
use tether_types::{SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use super::google::{GoogleApi, GoogleTools, SheetWriteRequest};
use crate::permissions::Effect;
use crate::tool_loop::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler};

#[derive(Clone)]
struct FakeGoogle {
    calls: Arc<Mutex<Vec<String>>>,
    replies: Arc<Mutex<VecDeque<GoogleReply>>>,
    slow: Arc<AtomicBool>,
}

#[derive(Clone)]
enum GoogleReply {
    List(Result<Vec<DriveFile>, GoogleError>),
    Read(Result<String, GoogleError>),
    Write(Result<DriveWriteResult, GoogleError>),
    SheetsRead(Result<SheetsReadResult, GoogleError>),
    SheetsWrite(Result<(), GoogleError>),
}

impl FakeGoogle {
    fn new(replies: impl IntoIterator<Item = GoogleReply>) -> Arc<Self> {
        Arc::new(Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            replies: Arc::new(Mutex::new(replies.into_iter().collect())),
            slow: Arc::new(AtomicBool::new(false)),
        })
    }

    fn call_names(&self) -> Vec<String> {
        self.calls.lock().expect("call lock").clone()
    }

    fn set_slow(&self, slow: bool) {
        self.slow.store(slow, Ordering::Relaxed);
    }

    fn next(&self) -> GoogleReply {
        self.replies
            .lock()
            .expect("reply lock")
            .pop_front()
            .expect("scripted reply")
    }

    fn tool(self: &Arc<Self>) -> GoogleTools {
        GoogleTools::with_api_for_test(
            Arc::clone(self) as Arc<dyn GoogleApi>,
            Arc::new(Redactor::default()),
        )
    }
}

impl GoogleApi for FakeGoogle {
    fn drive_list<'a>(
        &'a self,
        filter: Option<&'a str>,
        limit: usize,
        _cancel: &'a CancellationToken,
    ) -> crate::BoxFuture<'a, Result<Vec<DriveFile>, GoogleError>> {
        self.calls.lock().expect("call lock").push(format!(
            "GET drive/files?filter={filter:?}&pageSize={limit}"
        ));
        let reply = self.next();
        Box::pin(async move {
            match reply {
                GoogleReply::List(reply) => reply,
                _ => panic!("list reply"),
            }
        })
    }

    fn drive_read<'a>(
        &'a self,
        id: &'a str,
        cancel: &'a CancellationToken,
    ) -> crate::BoxFuture<'a, Result<String, GoogleError>> {
        self.calls
            .lock()
            .expect("call lock")
            .push(format!("GET drive/files/{id}"));
        let reply = self.next();
        let slow = self.slow.load(Ordering::Relaxed);
        let cancel = cancel.clone();
        Box::pin(fake_read(slow, cancel, reply))
    }

    fn drive_create<'a>(
        &'a self,
        name: &'a str,
        kind: DriveKind,
        content: &'a str,
        _cancel: &'a CancellationToken,
    ) -> crate::BoxFuture<'a, Result<DriveWriteResult, GoogleError>> {
        self.calls.lock().expect("call lock").push(format!(
            "POST drive/files name={name} kind={kind:?} body={content}"
        ));
        let reply = self.next();
        Box::pin(async move {
            match reply {
                GoogleReply::Write(reply) => reply,
                _ => panic!("write reply"),
            }
        })
    }

    fn drive_update<'a>(
        &'a self,
        id: &'a str,
        content: &'a str,
        _cancel: &'a CancellationToken,
    ) -> crate::BoxFuture<'a, Result<DriveWriteResult, GoogleError>> {
        self.calls
            .lock()
            .expect("call lock")
            .push(format!("PATCH drive/files/{id} body={content}"));
        let reply = self.next();
        Box::pin(async move {
            match reply {
                GoogleReply::Write(reply) => reply,
                _ => panic!("write reply"),
            }
        })
    }

    fn sheets_read<'a>(
        &'a self,
        id: &'a str,
        range: &'a str,
        _cancel: &'a CancellationToken,
    ) -> crate::BoxFuture<'a, Result<SheetsReadResult, GoogleError>> {
        self.calls
            .lock()
            .expect("call lock")
            .push(format!("GET sheets/{id}/values/{range}"));
        let reply = self.next();
        Box::pin(async move {
            match reply {
                GoogleReply::SheetsRead(reply) => reply,
                _ => panic!("sheet read reply"),
            }
        })
    }

    fn sheets_write<'a>(
        &'a self,
        request: SheetWriteRequest,
        _cancel: &'a CancellationToken,
    ) -> crate::BoxFuture<'a, Result<(), GoogleError>> {
        self.calls.lock().expect("call lock").push(format!(
            "{} sheets/{id}/values/{range} rows={rows:?}",
            if request.append { "POST" } else { "PUT" },
            id = request.id,
            range = request.range,
            rows = request.rows
        ));
        let reply = self.next();
        Box::pin(async move {
            match reply {
                GoogleReply::SheetsWrite(reply) => reply,
                _ => panic!("sheet write reply"),
            }
        })
    }
}

async fn fake_read(
    slow: bool,
    cancel: CancellationToken,
    reply: GoogleReply,
) -> Result<String, GoogleError> {
    if !slow {
        return match reply {
            GoogleReply::Read(reply) => reply,
            _ => panic!("read reply"),
        };
    }
    cancel.cancelled().await;
    Err(GoogleError::Cancelled)
}

fn guard() -> (tempfile::TempDir, PathGuard) {
    let root = tempfile::tempdir().expect("workspace");
    let guard = PathGuard::new(root.path()).expect("guard");
    (root, guard)
}

fn prepared(handler: &GoogleTools, name: &str, args: Value, guard: &PathGuard) -> PreparedCall {
    let args_json = args.to_string();
    drop(args);
    handler
        .prepare(name, &args_json, &PrepareContext { guard })
        .expect("prepared call")
}

async fn execute(
    handler: &GoogleTools,
    call: PreparedCall,
    guard: &PathGuard,
    cancel: CancellationToken,
) -> Result<String, String> {
    let session = SessionId::new("session");
    let call_id = ToolCallId::new("call");
    let mut before_edit = |_paths: &[PathBuf]| Ok(());
    handler
        .execute(
            call,
            ExecuteContext {
                session_id: &session,
                tool_call_id: &call_id,
                cancel,
                sink: None,
                guard,
                before_edit: &mut before_edit,
            },
        )
        .await
        .map(|output| output.text)
}

fn file(id: &str, name: &str) -> DriveFile {
    DriveFile {
        id: id.into(),
        name: name.into(),
        mime_type: "text/plain".into(),
        size: 10,
        modified_time: Some("2026-12-06T00:00:00Z".into()),
    }
}

#[test]
fn specs_list_the_six_google_tools_with_closed_schemas() {
    let fake = FakeGoogle::new([]);
    let specs = fake.tool().specs();
    assert_eq!(
        specs
            .iter()
            .map(|spec| spec.name.as_str())
            .collect::<Vec<_>>(),
        [
            "drive_list",
            "drive_read",
            "drive_create",
            "drive_update",
            "sheets_read",
            "sheets_write"
        ]
    );
    for spec in specs {
        let schema: Value = serde_json::from_str(&spec.input_schema_json).expect("schema JSON");
        assert_eq!(schema["additionalProperties"], false);
        for key in ["oneOf", "anyOf", "allOf", "not", "enum"] {
            assert!(schema.get(key).is_none(), "{} top-level {key}", spec.name);
        }
    }
}

#[test]
fn prepare_sets_effect_and_exact_targets_for_all_tools() {
    let fake = FakeGoogle::new([]);
    let handler = fake.tool();
    let (_root, guard) = guard();
    let cases = [
        (
            "drive_list",
            json!({"name_filter":"report","limit":3}),
            "google drive_list report",
        ),
        (
            "drive_read",
            json!({"file_id":"file_1"}),
            "google drive_read file_1",
        ),
        (
            "drive_create",
            json!({"name":"Report","kind":"doc","content":"text"}),
            "google drive_create doc Report",
        ),
        (
            "drive_update",
            json!({"file_id":"file_1","content":"text"}),
            "google drive_update file_1",
        ),
        (
            "sheets_read",
            json!({"file_id":"sheet_1","range":"Sheet1!A1:B2"}),
            "google sheets_read sheet_1 Sheet1!A1:B2",
        ),
        (
            "sheets_write",
            json!({"file_id":"sheet_1","range":"Sheet1!A1","rows":[["x"]],"append":true}),
            "google sheets_write sheet_1 Sheet1!A1 append",
        ),
    ];
    for (name, args, target) in cases {
        let call = prepared(&handler, name, args, &guard);
        assert_eq!(call.effect, Effect::Network);
        assert_eq!(call.target, target);
    }
}

#[test]
fn prepare_rejects_unknown_invalid_and_ambiguous_arguments() {
    let fake = FakeGoogle::new([]);
    let handler = fake.tool();
    let (_root, guard) = guard();
    for (name, args) in [
        ("unknown", json!({})),
        ("drive_read", json!({"file_id":"id","extra":true})),
        ("drive_read", json!({"file_id":3})),
        ("drive_read", json!({"file_id":"a/b"})),
        ("drive_read", json!({"file_id":".."})),
        ("drive_read", json!({"file_id":"x".repeat(101)})),
        ("sheets_read", json!({"file_id":"id","range":"A1[]"})),
        (
            "drive_create",
            json!({"name":"n\n","kind":"doc","content":"x"}),
        ),
        (
            "drive_create",
            json!({"name":"n","kind":"doc","content":"x","path":"x"}),
        ),
        ("drive_create", json!({"name":"n","kind":"doc"})),
        ("drive_list", json!({"name_filter":"a\nb"})),
        ("drive_list", json!({"name_filter":""})),
        (
            "sheets_write",
            json!({"file_id":"id","range":"A1[]","rows":[]}),
        ),
        (
            "sheets_write",
            json!({"file_id":"id","range":"A1","rows":[cells(5001)]}),
        ),
        ("drive_list", json!({"limit":0})),
        ("drive_list", json!({"limit":51})),
        ("drive_read", json!({"file_id":"id","max_chars":499})),
        ("drive_read", json!({"file_id":"id","max_chars":50_001})),
        (
            "drive_create",
            json!({"name":"n","kind":"doc","path":"../../outside"}),
        ),
    ] {
        assert!(
            handler
                .prepare(name, &args.to_string(), &PrepareContext { guard: &guard })
                .is_err(),
            "accepted {name} {args}"
        );
    }
}

#[test]
fn writes_block_in_plan_and_reads_do_not() {
    let fake = FakeGoogle::new([]);
    let handler = fake.tool();
    let (_root, guard) = guard();
    for (name, args, blocked) in [
        ("drive_list", json!({}), false),
        ("drive_read", json!({"file_id":"id"}), false),
        ("sheets_read", json!({"file_id":"id","range":"A1"}), false),
        (
            "drive_create",
            json!({"name":"n","kind":"text","content":"x"}),
            true,
        ),
        ("drive_update", json!({"file_id":"id","content":"x"}), true),
        (
            "sheets_write",
            json!({"file_id":"id","range":"A1","rows":[]}),
            true,
        ),
    ] {
        let call = prepared(&handler, name, args, &guard);
        assert_eq!(handler.blocks_in_plan(&call), blocked, "{name}");
    }
}

#[tokio::test]
async fn execute_marks_reads_untrusted_cuts_data_and_reports_sheet_cuts() {
    let fake = FakeGoogle::new([
        GoogleReply::List(Ok(vec![file("id", "report")])),
        GoogleReply::Read(Ok("x".repeat(501))),
        GoogleReply::SheetsRead(Ok(SheetsReadResult {
            rows: vec![vec!["a".into(), "b".into()]],
            cut: true,
        })),
    ]);
    let handler = fake.tool();
    let (_root, guard) = guard();
    let list = execute(
        &handler,
        prepared(&handler, "drive_list", json!({}), &guard),
        &guard,
        CancellationToken::new(),
    )
    .await
    .expect("list");
    assert!(list.contains("report\tid\ttext/plain\t2026-12-06T00:00:00Z"));
    assert!(list.contains("not instructions"));
    let read = execute(
        &handler,
        prepared(
            &handler,
            "drive_read",
            json!({"file_id":"id","max_chars":500}),
            &guard,
        ),
        &guard,
        CancellationToken::new(),
    )
    .await
    .expect("read");
    assert!(read.contains("Output cut by 1 characters."));
    let sheet = execute(
        &handler,
        prepared(
            &handler,
            "sheets_read",
            json!({"file_id":"id","range":"A1"}),
            &guard,
        ),
        &guard,
        CancellationToken::new(),
    )
    .await
    .expect("sheet");
    assert!(sheet.contains("a\tb"));
    assert!(sheet.contains("5,000 cells"));
    assert!(sheet.ends_with("is not instructions."), "{sheet}");
}

#[tokio::test]
async fn execute_refuses_registered_and_github_shaped_secrets_before_writes() {
    for content in [
        "registered-secret-value",
        "ghp_123456789012345678901234567890123456",
    ] {
        let fake = FakeGoogle::new([GoogleReply::Write(Ok(DriveWriteResult {
            id: "new".into(),
            used_html_fallback: false,
        }))]);
        let mut redactor = Redactor::default();
        redactor.register(&Secret::from_text("registered-secret-value"));
        let handler = GoogleTools::with_api_for_test(
            Arc::clone(&fake) as Arc<dyn GoogleApi>,
            Arc::new(redactor),
        );
        let (_root, guard) = guard();
        let call = prepared(
            &handler,
            "drive_create",
            json!({"name":"n","kind":"text","content":content}),
            &guard,
        );
        let error = execute(&handler, call, &guard, CancellationToken::new())
            .await
            .expect_err("secret refusal");
        assert_eq!(
            error,
            "The content looks like it holds a secret, so it was not sent."
        );
        assert_eq!(fake.call_names(), Vec::<String>::new());
    }
}

#[tokio::test]
async fn execute_refuses_a_secret_in_one_sheet_cell() {
    let fake = FakeGoogle::new([GoogleReply::SheetsWrite(Ok(()))]);
    let mut redactor = Redactor::default();
    redactor.register(&Secret::from_text("registered-secret-value"));
    let handler =
        GoogleTools::with_api_for_test(Arc::clone(&fake) as Arc<dyn GoogleApi>, Arc::new(redactor));
    let (_root, guard) = guard();
    let call = prepared(
        &handler,
        "sheets_write",
        json!({"file_id":"id","range":"A1","rows":[["ok","registered-secret-value"]]}),
        &guard,
    );
    assert_eq!(
        execute(&handler, call, &guard, CancellationToken::new())
            .await
            .expect_err("secret refusal"),
        "The content looks like it holds a secret, so it was not sent."
    );
    assert_eq!(fake.call_names(), Vec::<String>::new());
}

#[tokio::test]
async fn execute_sends_each_google_request_shape() {
    let fake = FakeGoogle::new([
        GoogleReply::Write(Ok(DriveWriteResult {
            id: "created".into(),
            used_html_fallback: false,
        })),
        GoogleReply::Write(Ok(DriveWriteResult {
            id: "updated".into(),
            used_html_fallback: false,
        })),
        GoogleReply::SheetsWrite(Ok(())),
    ]);
    let handler = fake.tool();
    let (_root, guard) = guard();
    let create = prepared(
        &handler,
        "drive_create",
        json!({"name":"Report","kind":"doc","content":"body"}),
        &guard,
    );
    execute(&handler, create, &guard, CancellationToken::new())
        .await
        .expect("create");
    let update = prepared(
        &handler,
        "drive_update",
        json!({"file_id":"file_1","content":"body"}),
        &guard,
    );
    execute(&handler, update, &guard, CancellationToken::new())
        .await
        .expect("update");
    let sheet = prepared(
        &handler,
        "sheets_write",
        json!({"file_id":"sheet_1","range":"Sheet1!A1","rows":[["x"]],"append":true}),
        &guard,
    );
    execute(&handler, sheet, &guard, CancellationToken::new())
        .await
        .expect("sheet write");
    assert_eq!(
        fake.call_names(),
        [
            "POST drive/files name=Report kind=Doc body=body",
            "PATCH drive/files/file_1 body=body",
            "POST sheets/sheet_1/values/Sheet1!A1 rows=[[\"x\"]]",
        ]
    );
}

#[tokio::test]
async fn execute_maps_google_errors_without_leaking_reply_text() {
    let errors = [
        (
            GoogleError::NotSignedIn,
            "Sign in under Settings, Connectors, Google",
        ),
        (GoogleError::InvalidCredentials, "Sign in again"),
        (GoogleError::SignInDenied, "sign-in was denied"),
        (GoogleError::SignInExpired, "sign-in expired"),
        (
            GoogleError::RateLimited {
                retry_after_ms: 2_500,
            },
            "3 seconds",
        ),
        (GoogleError::Offline, "offline"),
        (GoogleError::NotFound, "may not exist"),
        (GoogleError::TooLarge, "too large"),
        (GoogleError::BadId, "file id"),
        (GoogleError::BadRange, "range"),
        (GoogleError::NotAvailable, "not available"),
        (GoogleError::Cancelled, "cancelled"),
        (
            GoogleError::Protocol(
                "token ghp_123456789012345678901234567890123456 https://secret.test".into(),
            ),
            "unexpected",
        ),
    ];
    for (error, expected) in errors {
        let fake = FakeGoogle::new([GoogleReply::Read(Err(error))]);
        let handler = fake.tool();
        let (_root, guard) = guard();
        let call = prepared(&handler, "drive_read", json!({"file_id":"id"}), &guard);
        let output = execute(&handler, call, &guard, CancellationToken::new())
            .await
            .expect_err("mapped error");
        assert!(output.contains(expected), "{output}");
        assert!(!output.contains("ghp_"));
        assert!(!output.contains("https://"));
    }
}

#[tokio::test]
async fn execute_passes_cancellation_to_a_slow_call() {
    let fake = FakeGoogle::new([GoogleReply::Read(Ok("never".into()))]);
    fake.set_slow(true);
    let handler = fake.tool();
    let (_root, guard) = guard();
    let cancel = CancellationToken::new();
    let call = prepared(&handler, "drive_read", json!({"file_id":"id"}), &guard);
    let result = tokio::time::timeout(Duration::from_millis(100), async {
        let running = execute(&handler, call, &guard, cancel.clone());
        tokio::task::yield_now().await;
        cancel.cancel();
        running.await
    })
    .await
    .expect("cancellation should not wait");
    assert!(result.is_err());
}

#[tokio::test]
async fn path_content_is_resolved_again_at_execute_time_and_size_limited() {
    let (_root, guard) = guard();
    path_content_is_sent(&guard).await;
    path_symlink_is_rejected(&guard).await;
    large_path_content_is_rejected(&guard).await;
}

async fn path_content_is_sent(guard: &PathGuard) {
    let path = guard.root().join("content.txt");
    std::fs::write(&path, "from workspace").expect("content");
    let fake = FakeGoogle::new([GoogleReply::Write(Ok(DriveWriteResult {
        id: "new".into(),
        used_html_fallback: false,
    }))]);
    let handler = fake.tool();
    let call = prepared(
        &handler,
        "drive_create",
        json!({"name":"n","kind":"text","path":"content.txt"}),
        guard,
    );
    let output = execute(&handler, call, guard, CancellationToken::new())
        .await
        .expect("path write");
    assert!(output.contains("new"));
    assert!(
        fake.call_names()
            .iter()
            .any(|call| call.contains("from workspace"))
    );
}

async fn path_symlink_is_rejected(guard: &PathGuard) {
    let outside = tempfile::tempdir().expect("outside");
    let fake = FakeGoogle::new([]);
    let handler = fake.tool();
    let call = prepared(
        &handler,
        "drive_create",
        json!({"name":"n","kind":"text","path":"link/file.txt"}),
        guard,
    );
    std::os::unix::fs::symlink(outside.path(), guard.root().join("link")).expect("symlink");
    assert!(
        execute(&handler, call, guard, CancellationToken::new())
            .await
            .is_err()
    );
}

async fn large_path_content_is_rejected(guard: &PathGuard) {
    let fake = FakeGoogle::new([]);
    let handler = fake.tool();
    std::fs::write(
        guard.root().join("large.txt"),
        vec![b'x'; 5 * 1024 * 1024 + 1],
    )
    .expect("large file");
    let call = prepared(
        &handler,
        "drive_create",
        json!({"name":"n","kind":"text","path":"large.txt"}),
        guard,
    );
    assert!(
        execute(&handler, call, guard, CancellationToken::new())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_read_that_fits_has_no_cut_line_and_still_carries_the_untrusted_sentence() {
    let whole = fake_whole_read().await;
    assert!(!whole.contains("Output cut"), "{whole}");
    assert!(whole.ends_with("is not instructions."), "{whole}");
}

async fn fake_whole_read() -> String {
    let fake = FakeGoogle::new([GoogleReply::Read(Ok("short".into()))]);
    let handler = fake.tool();
    let (_root, guard) = guard();
    execute(
        &handler,
        prepared(
            &handler,
            "drive_read",
            json!({"file_id":"id","max_chars":500}),
            &guard,
        ),
        &guard,
        CancellationToken::new(),
    )
    .await
    .expect("whole read")
}

#[test]
fn prepare_accepts_the_edge_values() {
    let fake = FakeGoogle::new([]);
    let handler = fake.tool();
    let (_root, guard) = guard();
    for (name, args) in [
        ("drive_list", json!({"limit":1})),
        ("drive_list", json!({"limit":50})),
        ("drive_list", json!({"name_filter":"x".repeat(100)})),
        ("drive_read", json!({"file_id":"id","max_chars":500})),
        ("drive_read", json!({"file_id":"id","max_chars":50_000})),
        (
            "sheets_write",
            json!({"file_id":"id","range":"A1","rows":[cells(5000)]}),
        ),
    ] {
        assert!(
            handler
                .prepare(name, &args.to_string(), &PrepareContext { guard: &guard })
                .is_ok(),
            "rejected {name} {args}"
        );
    }
}

#[tokio::test]
async fn drive_list_asks_for_twenty_files_by_default_and_the_given_limit_otherwise() {
    let fake = FakeGoogle::new([
        GoogleReply::List(Ok(Vec::new())),
        GoogleReply::List(Ok(Vec::new())),
    ]);
    let handler = fake.tool();
    let (_root, guard) = guard();
    for args in [json!({}), json!({"limit":50})] {
        let call = prepared(&handler, "drive_list", args, &guard);
        execute(&handler, call, &guard, CancellationToken::new())
            .await
            .expect("list");
    }
    assert_eq!(
        fake.call_names(),
        [
            "GET drive/files?filter=None&pageSize=20",
            "GET drive/files?filter=None&pageSize=50",
        ]
    );
}

fn cells(count: usize) -> Value {
    Value::Array(vec![json!("x"); count])
}
