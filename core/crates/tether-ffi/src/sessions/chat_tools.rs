//! The private folder and the restricted tool list of a chat session.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tether_engine::{
    Approver, BackgroundProcesses, EnvironmentSource, KnowledgeTools, SessionTools,
    SkillCatalogSource, ToolHandler, ToolRuntime, WebTools,
};
use tether_store::{BlobStore, ProjectKind, ProjectRecord, SessionRecord, Store, project_dir};
use tether_types::SessionId;
use tether_workspace::PathGuard;

use super::SessionRuntimeError;
use super::artifact_source;
use super::environment::LiveEnvironment;
use super::open::{SessionToolRuntime, ToolWiring, skill_catalog};
use super::skill_install_tool::SkillInstallTool;

/// The folder that holds one chat's files: `<chat workspace folder>/<session id>`. It is not
/// created here.
pub(crate) fn chat_folder(
    workspaces_root: &Path,
    chat_workspace: &ProjectRecord,
    session_id: &SessionId,
) -> PathBuf {
    project_dir(workspaces_root, chat_workspace).join(session_id.as_str())
}

/// Returns the file root for a session. A project session uses its project folder. A chat uses
/// its own folder, which is created on first use.
///
/// # Errors
/// Returns `Unavailable` when the project is absent or the folder cannot be created.
pub(super) fn session_root(
    workspaces_root: &Path,
    store: &Store,
    session: &SessionRecord,
) -> Result<PathBuf, SessionRuntimeError> {
    let project = store
        .load_project(&session.project_id)
        .map_err(|_| SessionRuntimeError::Unavailable)?
        .ok_or(SessionRuntimeError::Unavailable)?;
    if project.kind != ProjectKind::Chat {
        return Ok(project_dir(workspaces_root, &project));
    }
    let folder = chat_folder(workspaces_root, &project, &session.id);
    fs::create_dir_all(&folder).map_err(|_| SessionRuntimeError::Unavailable)?;
    Ok(folder)
}

/// Builds the tool runtime for a chat. It has file, explore, session, web, and knowledge tools,
/// and no run, Git, CI, MCP, Google, process, or environment tools. Its guard is the chat folder.
pub(super) fn chat_tool_runtime(
    session: &SessionRecord,
    wiring: ToolWiring<'_>,
    folder: PathBuf,
) -> Result<SessionToolRuntime, SessionRuntimeError> {
    let guard = PathGuard::new(folder).map_err(|_| SessionRuntimeError::Unavailable)?;
    let mode = Arc::new(Mutex::new(session.mode));
    let environment: Arc<dyn EnvironmentSource> = Arc::new(LiveEnvironment::new_chat(
        wiring.database_path,
        wiring.files_root,
        session.project_id.clone(),
        Arc::clone(&mode),
    ));
    let blob_root = wiring
        .root
        .parent()
        .ok_or(SessionRuntimeError::Unavailable)?
        .join("blobs");
    let blobs = BlobStore::open(blob_root).map_err(|_| SessionRuntimeError::Unavailable)?;
    let handlers = chat_handlers(session, &wiring, blobs.clone())?;
    let background = Arc::new(BackgroundProcesses::new(
        session.id.clone(),
        Arc::clone(&wiring.sink),
    ));
    let approver: Arc<dyn Approver> = wiring.approver;
    Ok(SessionToolRuntime {
        tools: ToolRuntime {
            guard,
            blobs,
            approver,
            mode,
            handlers,
            linter: None,
        },
        background,
        environment,
        mcp_manager: None,
        mcp_cancel: tokio_util::sync::CancellationToken::new(),
    })
}

/// The handlers a chat adds to the file and explore tools: questions, web fetch, and knowledge.
fn chat_handlers(
    session: &SessionRecord,
    wiring: &ToolWiring<'_>,
    blobs: BlobStore,
) -> Result<Vec<Arc<dyn ToolHandler>>, SessionRuntimeError> {
    let session_store =
        Store::open(wiring.database_path).map_err(|_| SessionRuntimeError::Unavailable)?;
    let knowledge_store =
        Store::open(wiring.database_path).map_err(|_| SessionRuntimeError::Unavailable)?;
    let catalog_database = wiring.database_path.to_owned();
    let catalog_files_root = wiring.files_root.to_owned();
    let catalog_project_id = session.project_id.clone();
    let catalog_source: SkillCatalogSource = Arc::new(move || {
        let catalog_store = Store::open(&catalog_database)
            .map_err(|_| "could not open the skill catalog store".to_owned())?;
        skill_catalog(
            &catalog_store,
            None,
            &catalog_files_root,
            &catalog_project_id,
        )
        .map_err(|_| "could not discover skills".to_owned())
    });
    Ok(vec![
        Arc::new(SessionTools::with_blobs(
            wiring.approver.questions(),
            Arc::new(Mutex::new(session_store)),
            blobs,
        )),
        Arc::new(WebTools::new().map_err(|_| SessionRuntimeError::Unavailable)?),
        Arc::new(KnowledgeTools::new(
            catalog_source,
            wiring.files_root.join("skills"),
            wiring.files_root.join("memory"),
            wiring.files_root.join("memory").join("vault"),
            Arc::new(Mutex::new(knowledge_store)),
        )),
        SkillInstallTool::from_wiring(wiring, None)?,
        artifact_source::handler(wiring, session)?,
    ])
}
