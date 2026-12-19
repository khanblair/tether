use super::open::{ToolWiring, session_tool_runtime};
use super::*;
use crate::{SecretsPlatform, SecretsPlatformFailure};
use tether_engine::{ExecuteContext, PrepareContext};
use tether_store::Store;
use tether_types::{ModelRef, PermissionMode, ProjectId, Provider, SessionId};

struct PlainPlatform;

impl SecretsPlatform for PlainPlatform {
    fn wrap(
        &self,
        plaintext: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(
        &self,
        wrapped: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

struct EngineNoopSink;

impl tether_engine::EventSink for EngineNoopSink {
    fn on_event(&self, _event: tether_types::CoreEvent) {}
}

fn seeded_session(db: &std::path::Path) -> SessionId {
    let mut store = Store::open(db).unwrap();
    let project = ProjectId::new("01TESTPROJECT00000000000000");
    rusqlite::Connection::open(db)
        .unwrap()
        .execute(
            "INSERT INTO projects (id, name, path, created_at) VALUES (?1, 'Test', 'test', 1)",
            [project.as_str()],
        )
        .unwrap();
    store
        .create_session(
            &project,
            &ModelRef {
                provider: Provider::Anthropic,
                model_id: "test-model".into(),
            },
            PermissionMode::Ask,
            1,
        )
        .unwrap()
        .id
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "The FFI live wiring test keeps one session fixture and both live checks together."
)]
fn opened_workspace_tools_read_linux_and_skills_live() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("tether.db");
    let session_id = seeded_session(&db);
    let workspace_root = dir.path().join("workspaces");
    std::fs::create_dir_all(workspace_root.join("test")).unwrap();
    let store = Store::open(&db).unwrap();
    let session = store.load_session(&session_id).unwrap().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(PlainPlatform),
    );
    let task_runtime = tokio::runtime::Runtime::new().unwrap();
    let runtime = session_tool_runtime(
        &store,
        &session,
        ToolWiring {
            root: &workspace_root,
            files_root: dir.path(),
            database_path: &db,
            approver: Arc::new(ApprovalBroker::new()),
            vault,
            sink: Arc::new(EngineNoopSink),
            runtime: task_runtime.handle().clone(),
            staged_mcp_env: Arc::new(crate::mcp_staged_env::StagedMcpEnv::new()),
        },
    )
    .unwrap();
    assert!(runtime.tools.handlers.iter().any(|handler| {
        handler
            .specs()
            .iter()
            .any(|spec| spec.name == "environment")
    }));
    let run = runtime
        .tools
        .handlers
        .iter()
        .find(|handler| handler.specs().iter().any(|spec| spec.name == "run"))
        .unwrap();
    let run_args = r#"{"command":"npm test"}"#;
    assert!(
        run.prepare(
            "run",
            run_args,
            &PrepareContext {
                guard: &runtime.tools.guard,
            },
        )
        .is_err()
    );
    write_live_executor_files(dir.path());
    let call = run
        .prepare(
            "run",
            run_args,
            &PrepareContext {
                guard: &runtime.tools.guard,
            },
        )
        .unwrap();
    assert_eq!(call.executor, Some(tether_types::Executor::Linux));

    let knowledge = runtime
        .tools
        .handlers
        .iter()
        .find(|handler| handler.specs().iter().any(|spec| spec.name == "skill_view"))
        .unwrap();
    std::fs::create_dir_all(dir.path().join("skills/live")).unwrap();
    std::fs::write(
        dir.path().join("skills/live/SKILL.md"),
        "---\nname: live\ndescription: Live skill\n---\nLive body",
    )
    .unwrap();
    let view = knowledge
        .prepare(
            "skill_view",
            r#"{"name":"live"}"#,
            &PrepareContext {
                guard: &runtime.tools.guard,
            },
        )
        .unwrap();
    let session = SessionId::new("session");
    let call_id = tether_types::ToolCallId::new("call");
    let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
    let test_runtime = tokio::runtime::Runtime::new().unwrap();
    let output = test_runtime
        .block_on(knowledge.execute(
            view,
            ExecuteContext {
                session_id: &session,
                tool_call_id: &call_id,
                cancel: tokio_util::sync::CancellationToken::new(),
                sink: None,
                guard: &runtime.tools.guard,
                before_edit: &mut before_edit,
            },
        ))
        .unwrap();
    assert_eq!(output.text, "Live body");
}

fn write_live_executor_files(root: &std::path::Path) {
    let proot = root.join("proot");
    let loader = root.join("loader");
    std::fs::write(&proot, b"proot").unwrap();
    std::fs::write(&loader, b"loader").unwrap();
    std::fs::create_dir_all(root.join("executors")).unwrap();
    std::fs::write(
        root.join("executors/paths.conf"),
        format!(
            "packs_root={}\nlinux_root={}\nproot_path={}\nloader_path={}\n",
            root.join("packs").display(),
            root.join("linux").display(),
            proot.display(),
            loader.display()
        ),
    )
    .unwrap();
    let linux = root.join("linux");
    std::fs::create_dir_all(linux.join("rootfs/alpine")).unwrap();
    std::fs::write(
        linux.join("rootfs/alpine.json"),
        serde_json::json!({
            "alpine_version": "3.20",
            "image": {
                "arch": "aarch64",
                "url": "https://example.invalid/alpine.tar.gz",
                "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "size_bytes": 1,
                "max_extracted_bytes": 1
            },
            "files": [],
            "ready": true,
            "skipped_special": 0
        })
        .to_string(),
    )
    .unwrap();
}

fn session_tool_names(with_refresh_token: bool) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("tether.db");
    let session_id = seeded_session(&db);
    let workspace_root = dir.path().join("workspaces");
    std::fs::create_dir_all(workspace_root.join("test")).unwrap();
    let store = Store::open(&db).unwrap();
    let session = store.load_session(&session_id).unwrap().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(PlainPlatform),
    );
    if with_refresh_token {
        vault
            .put("connector-google-refresh", "fake-refresh-token")
            .unwrap();
    }
    let task_runtime = tokio::runtime::Runtime::new().unwrap();
    let runtime = session_tool_runtime(
        &store,
        &session,
        ToolWiring {
            root: &workspace_root,
            files_root: dir.path(),
            database_path: &db,
            approver: Arc::new(ApprovalBroker::new()),
            vault,
            sink: Arc::new(EngineNoopSink),
            runtime: task_runtime.handle().clone(),
            staged_mcp_env: Arc::new(crate::mcp_staged_env::StagedMcpEnv::new()),
        },
    )
    .unwrap();
    runtime
        .tools
        .handlers
        .iter()
        .flat_map(|handler| handler.specs())
        .map(|spec| spec.name)
        .collect()
}

#[test]
fn an_opened_session_lists_the_google_tools_only_when_configured_and_signed_in() {
    let _config = crate::google::google_config_test_lock();
    crate::configure_google("fake-client-id".into(), "fake-client-secret".into());
    let signed_in = session_tool_names(true);
    let signed_out = session_tool_names(false);
    crate::configure_google(String::new(), String::new());
    let unconfigured = session_tool_names(true);

    for name in ["drive_list", "drive_read", "sheets_write"] {
        assert!(signed_in.iter().any(|tool| tool == name), "{name}");
        assert!(!signed_out.iter().any(|tool| tool == name), "{name}");
        assert!(!unconfigured.iter().any(|tool| tool == name), "{name}");
    }
}
