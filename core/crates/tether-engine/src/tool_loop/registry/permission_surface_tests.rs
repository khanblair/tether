//! Pins the tools that can reach permission settings. A new tool must be added to the
//! allowlist on purpose, and no tool result text can change the permission mode.

use std::sync::{Arc, Mutex};

use tether_types::{CoreEvent, ProjectId, SessionId};
use tokio_util::sync::CancellationToken;

use super::super::registry::ToolRegistry;
use crate::executors::{CiRunRequest, ExecutorError, RunReport};
use crate::{
    Answer, Asker, BackgroundProcesses, CiLogResult, CiLogsRequest, CiRunService, CiTools,
    EnvironmentTool, EventSink, GitIdentityReader, GitRemoteWriter, GitTools, GitToolsConfig,
    GithubClientFactory, KnowledgeTools, McpAddHandler, McpAddOutcome, McpAddRequest, McpManager,
    McpServerAdder, McpServerSummary, McpToolsHandler, NoEnvironment, ProcessTools,
    QuestionRequest, SessionTools, TransportFactory, WebTools,
};

/// Every tool name a fully built session registry exposes, in sorted order.
const REGISTERED_TOOLS: &[&str] = &[
    "ask_user",
    "ci_logs",
    "ci_run",
    "delete_file",
    "edit_file",
    "environment",
    "explore",
    "git_branch",
    "git_commit",
    "git_diff",
    "git_init",
    "git_log",
    "git_push",
    "git_status",
    "github_api",
    "github_repo_create",
    "glob",
    "grep",
    "list_dir",
    "mcp_add_server",
    "mcp_list_servers",
    "mcp_update_server",
    "memory",
    "move_file",
    "multi_edit",
    "pr_create",
    "pr_status",
    "preview",
    "process_list",
    "process_logs",
    "process_stop",
    "read_file",
    "run",
    "session_search",
    "skill_manage",
    "skill_view",
    "skills_list",
    "submit_plan",
    "todo_write",
    "tool_result_read",
    "vault_append",
    "vault_links",
    "vault_map",
    "vault_orphans",
    "vault_read",
    "vault_search",
    "vault_write",
    "web_fetch",
    "write_file",
];

struct NoAdder;

impl McpServerAdder for NoAdder {
    fn stdio_available(&self) -> bool {
        false
    }

    fn list_servers(&self) -> Vec<McpServerSummary> {
        Vec::new()
    }

    fn add_server<'a>(
        &'a self,
        _request: McpAddRequest,
        _tool_call_id: &'a tether_types::ToolCallId,
        _cancel: CancellationToken,
    ) -> crate::BoxFuture<'a, Result<McpAddOutcome, String>> {
        Box::pin(async { Err("not used".to_owned()) })
    }
}

struct NoSink;

impl EventSink for NoSink {
    fn on_event(&self, _event: CoreEvent) {}
}

struct NoAsker;

impl Asker for NoAsker {
    fn interactive(&self) -> bool {
        false
    }

    fn ask(
        &self,
        _request: QuestionRequest,
        _cancel: CancellationToken,
    ) -> crate::BoxFuture<'_, Answer> {
        Box::pin(async { Answer::Cancelled })
    }
}

struct NoCi;

impl CiRunService for NoCi {
    fn run<'a>(
        &'a self,
        _request: CiRunRequest,
        _setup: Option<String>,
        _sink: Option<&'a dyn EventSink>,
    ) -> crate::BoxFuture<'a, Result<RunReport, ExecutorError>> {
        Box::pin(async { Err(ExecutorError::Failed("not used".into())) })
    }

    fn logs(&self, _request: CiLogsRequest) -> crate::BoxFuture<'_, Result<CiLogResult, String>> {
        Box::pin(async { Err("not used".to_owned()) })
    }
}

struct NoIdentity;

impl GitIdentityReader for NoIdentity {
    fn identity(&self) -> Result<Option<tether_vcs::Identity>, String> {
        Ok(None)
    }
}

struct NoTransport;

impl TransportFactory for NoTransport {
    fn transport(&self) -> Result<Box<dyn tether_vcs::Transport>, String> {
        Err("not used".into())
    }
}

struct NoGithub;

impl GithubClientFactory for NoGithub {
    fn client(&self) -> Result<tether_vcs::GithubClient, String> {
        Err("not used".into())
    }
}

struct NoRemote;

impl GitRemoteWriter for NoRemote {
    fn set_remote(&self, _remote_url: &str, _default_branch: &str) -> Result<(), String> {
        Ok(())
    }
}

fn git_tools() -> GitTools {
    GitTools::new(GitToolsConfig {
        remote_url: None,
        default_branch: None,
        identity: Arc::new(NoIdentity),
        transport: Arc::new(NoTransport),
        github: Arc::new(NoGithub),
        github_owner: None,
        remote_writer: Arc::new(NoRemote),
        gates: Vec::new(),
        permission_mode: None,
    })
}

/// Builds the registry with every handler a session opens with, as the FFI does.
fn full_registry() -> ToolRegistry {
    let root = tempfile::tempdir().unwrap().keep();
    let guard = tether_workspace::PathGuard::new(&root).unwrap();
    let user_dir = root.join("skills");
    std::fs::create_dir_all(&user_dir).unwrap();
    let store = Arc::new(Mutex::new(tether_store::Store::open_in_memory().unwrap()));
    let processes = Arc::new(BackgroundProcesses::new(
        SessionId::new("session"),
        Arc::new(NoSink),
    ));
    let blobs = tether_store::BlobStore::open(root.join("blobs")).unwrap();
    let git = git_tools();
    let catalog_dir = user_dir.clone();
    let knowledge = KnowledgeTools::new(
        Arc::new(move || {
            Ok(tether_skills::SkillsCatalog::discover(
                tether_skills::DiscoverInput {
                    project_root: None,
                    project_trusted: false,
                    user_dir: &catalog_dir,
                    bundled: &[],
                },
            ))
        }),
        user_dir,
        root.join("memory"),
        root.join("vault"),
        Arc::clone(&store),
    );
    let handlers: Vec<Arc<dyn crate::ToolHandler>> = vec![
        Arc::new(SessionTools::with_blobs(Arc::new(NoAsker), store, blobs)),
        Arc::new(git),
        Arc::new(CiTools::new(
            Arc::new(NoCi),
            ProjectId::new("project"),
            "main".into(),
        )),
        Arc::new(McpToolsHandler::new(McpManager::new(Vec::new()))),
        Arc::new(McpAddHandler::new(Arc::new(NoAdder))),
        Arc::new(WebTools::new().unwrap()),
        Arc::new(knowledge),
        Arc::new(ProcessTools::new(processes)),
        Arc::new(EnvironmentTool::new(Arc::new(NoEnvironment))),
        Arc::new(crate::executors::RunTools::new(root.join("packs")).unwrap()),
    ];
    super::registry_with(guard, handlers).unwrap()
}

#[test]
fn registered_tools_match_the_reviewed_allowlist() {
    let mut names = full_registry()
        .specs()
        .into_iter()
        .map(|spec| spec.name)
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(
        names, REGISTERED_TOOLS,
        "review any new tool before adding it"
    );
}
