use super::open::{ToolWiring, session_tool_runtime};
use super::*;
use crate::{ProviderView, SecretsPlatform, SecretsPlatformFailure};
use tether_engine::ToolLoop;
use tether_types::{ModelRef, PermissionMode, Provider};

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

struct NoopSink;

impl EventSink for NoopSink {
    fn on_event(&self, _event: crate::CoreEventView) {}
}

struct EngineNoopSink;

impl tether_engine::EventSink for EngineNoopSink {
    fn on_event(&self, _event: tether_types::CoreEvent) {}
}

/// Opens a runtime on a fresh database in `dir`. The files root is `dir`, so the chat folders
/// live under `dir/workspaces`.
pub(super) fn runtime_in(dir: &Path) -> (Arc<SessionRuntime>, std::path::PathBuf) {
    let db = dir.join("tether.db");
    Store::open(&db).unwrap();
    let vault = SecretVault::new(
        dir.join("secrets").to_string_lossy().into_owned(),
        Arc::new(PlainPlatform),
    );
    let runtime = SessionRuntime::new(db.to_str().unwrap(), vault, Arc::new(NoopSink)).unwrap();
    (runtime, db)
}

pub(super) fn model() -> ModelRef {
    ModelRef {
        provider: Provider::Anthropic,
        model_id: "saved".into(),
    }
}

/// Builds the tool runtime for one session, then lists the tool names the model would see.
pub(super) fn tool_names_for(db: &Path, root: &Path, session_id: &SessionId) -> Vec<String> {
    let store = Store::open(db).unwrap();
    let session = store.load_session(session_id).unwrap().unwrap();
    let vault = SecretVault::new(
        root.join("secrets").to_string_lossy().into_owned(),
        Arc::new(PlainPlatform),
    );
    let task_runtime = tokio::runtime::Runtime::new().unwrap();
    let tools = session_tool_runtime(
        &store,
        &session,
        ToolWiring {
            root,
            files_root: root,
            database_path: db,
            approver: Arc::new(ApprovalBroker::new()),
            vault,
            sink: Arc::new(EngineNoopSink),
            runtime: task_runtime.handle().clone(),
            staged_mcp_env: Arc::new(crate::mcp_staged_env::StagedMcpEnv::new()),
        },
    )
    .unwrap();
    let registry = ToolLoop::with_handlers_and_linter(
        tools.tools.guard,
        tools.tools.handlers,
        tools.tools.linter,
    )
    .unwrap();
    registry.specs().into_iter().map(|spec| spec.name).collect()
}

/// Saves a project and its folder under `root`, then one session in it.
pub(super) fn project_session(db: &Path, root: &Path) -> SessionId {
    let mut store = Store::open(db).unwrap();
    let project = store.create_project("Demo", 1).unwrap();
    std::fs::create_dir_all(root.join(&project.path)).unwrap();
    store
        .create_session(&project.id, &model(), PermissionMode::Ask, 2)
        .unwrap()
        .id
}

#[test]
fn chat_session_is_marked_chat_and_hidden_from_projects() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let chat = runtime
        .create_chat_session(ProviderView::Anthropic, "saved")
        .unwrap();
    assert!(chat.is_chat);
    assert!(runtime.load_session(&chat.id).unwrap().is_chat);
    let listed = runtime.list_chat_sessions().unwrap();
    assert_eq!(
        listed.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        [chat.id.as_str()]
    );
    assert!(listed.iter().all(|session| session.is_chat));
    let projects = Store::open(&db).unwrap().list_projects().unwrap();
    assert!(projects.iter().all(|project| project.name != "Chats"));
}

#[test]
fn project_sessions_are_not_chats() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, db) = runtime_in(dir.path());
    let project = Store::open(&db).unwrap().create_project("Demo", 1).unwrap();
    let session = runtime
        .create_session(project.id.as_str(), ProviderView::Anthropic, "saved")
        .unwrap();
    assert!(!session.is_chat);
    assert!(!runtime.load_session(&session.id).unwrap().is_chat);
    let listed = runtime.list_sessions(project.id.as_str().into()).unwrap();
    assert!(listed.iter().all(|session| !session.is_chat));
    assert!(runtime.list_chat_sessions().unwrap().is_empty());
}

#[test]
fn create_chat_session_rejects_an_empty_model() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, _db) = runtime_in(dir.path());
    assert!(matches!(
        runtime.create_chat_session(ProviderView::Anthropic, "  "),
        Err(SessionRuntimeError::EmptyInput)
    ));
}

#[test]
fn archived_chats_leave_the_active_list() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, _db) = runtime_in(dir.path());
    let kept = runtime
        .create_chat_session(ProviderView::Anthropic, "saved")
        .unwrap();
    let archived = runtime
        .create_chat_session(ProviderView::Anthropic, "saved")
        .unwrap();
    runtime.archive_session(&archived.id, true).unwrap();
    let active = runtime.list_chat_sessions().unwrap();
    assert_eq!(
        active.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        [kept.id.as_str()]
    );
    let gone = runtime.list_archived_chat_sessions().unwrap();
    assert_eq!(
        gone.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        [archived.id.as_str()]
    );
    assert!(gone.iter().all(|session| session.is_chat));
}

#[test]
fn chat_preview_has_no_instructions_file_and_no_last_session() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, _db) = runtime_in(dir.path());
    let before = runtime.chat_session_preview().unwrap();
    assert_eq!(before.instructions_file, None);
    assert_eq!(before.instructions_lines, 0);
    runtime
        .create_chat_session(ProviderView::Anthropic, "saved")
        .unwrap();
    let after = runtime.chat_session_preview().unwrap();
    assert_eq!(after.instructions_file, None);
    assert_eq!(after.instructions_lines, 0);
    assert_eq!(after.last_session_title, None);
    assert_eq!(after.last_session_updated_at_ms, None);
}

#[test]
fn chat_tool_list_has_chat_tools_and_no_run_git_ci_mcp_or_google_tools() {
    let dir = tempfile::tempdir().unwrap();
    let (_runtime, db) = runtime_in(dir.path());
    let chat_id = Store::open(&db)
        .unwrap()
        .create_chat_session(&model(), PermissionMode::Ask, 3)
        .unwrap()
        .id;
    let names = tool_names_for(&db, dir.path(), &chat_id);
    for expected in CHAT_TOOLS {
        assert!(
            names.contains(&(*expected).to_owned()),
            "missing {expected}: {names:?}"
        );
    }
    for forbidden in FORBIDDEN_IN_CHAT {
        assert!(
            !names.contains(&(*forbidden).to_owned()),
            "{forbidden} in chat: {names:?}"
        );
    }
    for prefix in FORBIDDEN_PREFIXES {
        assert!(
            names.iter().all(|name| !name.starts_with(prefix)),
            "{prefix}: {names:?}"
        );
    }
}

#[test]
fn project_tool_list_keeps_the_run_and_git_tools() {
    let dir = tempfile::tempdir().unwrap();
    let (_runtime, db) = runtime_in(dir.path());
    let session_id = project_session(&db, dir.path());
    let names = tool_names_for(&db, dir.path(), &session_id);
    for expected in CHAT_TOOLS {
        assert!(
            names.contains(&(*expected).to_owned()),
            "missing {expected}: {names:?}"
        );
    }
    for expected in [
        "run",
        "git_init",
        "github_repo_create",
        "environment",
        "process_list",
    ] {
        assert!(
            names.contains(&expected.to_owned()),
            "missing {expected}: {names:?}"
        );
    }
}

#[test]
fn chat_file_root_is_its_own_folder_and_is_created() {
    let dir = tempfile::tempdir().unwrap();
    let (_runtime, db) = runtime_in(dir.path());
    let mut store = Store::open(&db).unwrap();
    let chat = store
        .create_chat_session(&model(), PermissionMode::Ask, 3)
        .unwrap();
    let root = dir.path().join("workspaces");
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(PlainPlatform),
    );
    let task_runtime = tokio::runtime::Runtime::new().unwrap();
    let tools = session_tool_runtime(
        &store,
        &chat,
        ToolWiring {
            root: &root,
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
    let expected = root.join("chats").join(chat.id.as_str());
    assert_eq!(
        tools.tools.guard.root(),
        expected.canonicalize().unwrap().as_path()
    );
    assert!(expected.is_dir());
    assert!(tools.tools.linter.is_none());
}

#[test]
fn delete_removes_the_chat_folder() {
    let dir = tempfile::tempdir().unwrap();
    let (runtime, _db) = runtime_in(dir.path());
    let chat = runtime
        .create_chat_session(ProviderView::Anthropic, "saved")
        .unwrap();
    let folder = dir
        .path()
        .join("workspaces")
        .join("chats")
        .join(chat.id.as_str());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("notes.md"), "draft").unwrap();
    runtime.delete_session(&chat.id).unwrap();
    assert!(!folder.exists());
    assert!(runtime.list_chat_sessions().unwrap().is_empty());
}

/// Tools a chat must have: files, explore, web fetch, knowledge, artifacts, and questions.
/// Native web search is a provider switch, not a tool, so it is not listed.
const CHAT_TOOLS: &[&str] = &[
    "read_file",
    "write_file",
    "edit_file",
    "list_dir",
    "glob",
    "grep",
    "explore",
    "web_fetch",
    "memory",
    "vault_search",
    "skill_view",
    "ask_user",
    "todo_write",
    "submit_plan",
    "artifact_create",
    "artifact_update",
    "artifact_read",
];

/// Tools a chat must not have: run and environment, Git and GitHub, CI, processes, preview,
/// and Google Drive. MCP tools are named `mcp__<server>__<tool>`.
const FORBIDDEN_IN_CHAT: &[&str] = &[
    "run",
    "environment",
    "github_api",
    "github_repo_create",
    "git_status",
    "git_init",
    "git_commit",
    "git_push",
    "pr_create",
    "ci_run",
    "ci_logs",
    "process_list",
    "process_logs",
    "process_stop",
    "preview",
    "drive_list",
    "drive_read",
    "drive_create",
    "drive_update",
    "mcp_add_server",
    "mcp_list_servers",
];

const FORBIDDEN_PREFIXES: &[&str] = &["git_", "pr_", "ci_", "process_", "drive_", "mcp__"];

#[test]
fn chat_environment_reports_no_git_run_or_ci_line() {
    use tether_engine::EnvironmentSource;
    let dir = tempfile::tempdir().unwrap();
    let (_runtime, db) = runtime_in(dir.path());
    let mode = Arc::new(Mutex::new(PermissionMode::Ask));
    let source = super::environment::LiveEnvironment::new_chat(
        &db,
        dir.path(),
        ProjectId::new("chat-workspace"),
        mode,
    );
    let report = source.report();
    assert!(report.chat);
    assert_eq!(report.issues().len(), 0);
    let text = report.render_block();
    assert!(text.contains("cannot run commands or code"), "{text}");
    assert!(
        text.lines().all(|line| !line.starts_with("Git:")
            && !line.starts_with("Run:")
            && !line.contains("CI")),
        "{text}"
    );
}

#[test]
fn chat_prompt_sections_ignore_the_chat_folder_but_project_sections_do_not() {
    use std::fs;
    use tether_store::project_dir;
    let dir = tempfile::tempdir().unwrap();
    let (runtime, _db) = runtime_in(dir.path());
    let sections = |runtime: &SessionRuntime, id: &str| {
        runtime
            .session_prompt_sections(id)
            .unwrap()
            .into_iter()
            .map(|section| (section.name, section.chars))
            .collect::<Vec<_>>()
    };
    let chat = runtime
        .create_chat_session(ProviderView::Anthropic, "saved")
        .unwrap();
    let folder = dir.path().join("workspaces").join("chats").join(&chat.id);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("AGENTS.md"), "Instructions in a chat folder.").unwrap();
    let before = sections(&runtime, &chat.id);
    runtime
        .project_roots
        .lock()
        .unwrap()
        .insert(SessionId::new(&chat.id), folder.clone());
    assert_eq!(sections(&runtime, &chat.id), before);

    let project = Store::open(&dir.path().join("tether.db"))
        .unwrap()
        .create_project("Demo", 1)
        .unwrap();
    let project_folder = project_dir(&dir.path().join("workspaces"), &project);
    fs::create_dir_all(&project_folder).unwrap();
    fs::write(
        project_folder.join("AGENTS.md"),
        "Instructions in a project.",
    )
    .unwrap();
    let session = runtime
        .create_session(project.id.as_str(), ProviderView::Anthropic, "saved")
        .unwrap();
    let plain = sections(&runtime, &session.id);
    runtime
        .project_roots
        .lock()
        .unwrap()
        .insert(SessionId::new(&session.id), project_folder);
    assert_ne!(sections(&runtime, &session.id), plain);
}
