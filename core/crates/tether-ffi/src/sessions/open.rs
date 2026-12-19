use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use tether_engine::{SessionActor, SessionActorOptions, SkillCatalogSource, ToolRuntime};
use tether_skills::{DiscoverInput, SkillsCatalog, skills_index};
use tether_store::{BlobStore, ProjectKind, SessionRecord, Store};
use tether_types::SessionId;
use tether_workspace::PathGuard;

use super::artifact_source;
use super::chat_tools::{chat_tool_runtime, session_root};
use super::environment::LiveEnvironment;
use super::mcp_wiring;
pub(super) use super::mcp_wiring::{SessionToolRuntime, ToolWiring};
use super::skill_install_tool;
use super::{
    SessionRunner, SessionRuntime, SessionRuntimeError, open_registry, provider_key,
    session_provider_factory,
};
use crate::git::current_project_remote;
use crate::google::google_handler;
use tokio_util::sync::CancellationToken;
impl SessionRuntime {
    #[expect(
        clippy::too_many_lines,
        reason = "The project and chat branches keep their complete wiring together."
    )]
    pub(super) fn open(
        &self,
        session_id: &str,
        workspaces_root: Option<&Path>,
    ) -> Result<Arc<SessionRunner>, SessionRuntimeError> {
        let id = SessionId::new(session_id);
        let mut runners = self
            .runners
            .lock()
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        if let Some(existing) = runners.get(&id) {
            return Ok(Arc::clone(existing));
        }
        let store = self.store()?;
        let session = store
            .load_session(&id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .ok_or(SessionRuntimeError::NotFound)?;
        let image_support = store
            .models(session.provider)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .into_iter()
            .find(|model| model.id == session.model_id)
            .map_or(tether_types::Support::Unknown, |model| model.caps.images);
        provider_key(&self.vault, session.provider)?;
        let provider_factory = session_provider_factory(Arc::clone(&self.vault), session.provider);
        let sink = self.session_sink();
        let (actor, handle, background, mcp_manager, mcp_cancel) = if let Some(root) =
            workspaces_root
        {
            let (tools, background, environment, mcp_manager, mcp_cancel) = session_tool_runtime(
                &store,
                &session,
                ToolWiring {
                    root,
                    files_root: &self.files_root,
                    database_path: Path::new(&self.database_path),
                    approver: Arc::clone(&self.broker),
                    vault: Arc::clone(&self.vault),
                    sink: Arc::clone(&sink),
                    runtime: self.runtime.handle().clone(),
                    staged_mcp_env: Arc::clone(&self.staged_mcp_env),
                },
            )?
            .into_parts();
            let project = store
                .load_project(&session.project_id)
                .map_err(|_| SessionRuntimeError::Unavailable)?
                .ok_or(SessionRuntimeError::Unavailable)?;
            // A chat's folder holds only files the model wrote, so its instruction and skill
            // files are not read. The guard root is still the folder for the file tools.
            let instruction_root =
                (project.kind == ProjectKind::Project).then(|| tools.guard.root());
            let catalog = skill_catalog(
                &store,
                instruction_root,
                &self.files_root,
                &session.project_id,
            )?;
            let sources = self.prompt_sources(
                &project.name,
                instruction_root.map(Path::to_owned),
                Some(skills_index(&catalog, 6_000)),
            );
            self.project_roots
                .lock()
                .map_err(|_| SessionRuntimeError::Unavailable)?
                .insert(id.clone(), tools.guard.root().to_owned());
            SessionActor::new_with_options(
                store,
                &id,
                provider_factory,
                sink,
                SessionActorOptions {
                    tools: Some(tools),
                    prompt_sources: sources,
                    network: Some(Arc::clone(&self.network)),
                    environment,
                    attachments_root: Some(self.files_root.join("attachments")),
                },
            )
            .map(|(actor, handle)| (actor, handle, Some(background), mcp_manager, mcp_cancel))
        } else {
            let project = store
                .load_project(&session.project_id)
                .map_err(|_| SessionRuntimeError::Unavailable)?
                .ok_or(SessionRuntimeError::Unavailable)?;
            let catalog = skill_catalog(&store, None, &self.files_root, &session.project_id)?;
            let sources =
                self.prompt_sources(&project.name, None, Some(skills_index(&catalog, 6_000)));
            let mode = Arc::new(Mutex::new(session.mode));
            let environment = Arc::new(LiveEnvironment::new(
                Path::new(&self.database_path),
                &self.files_root,
                session.project_id.clone(),
                Some(session.id.clone()),
                None,
                mode,
            ));
            SessionActor::new_with_options(
                store,
                &id,
                provider_factory,
                sink,
                SessionActorOptions {
                    tools: None,
                    prompt_sources: sources,
                    network: Some(Arc::clone(&self.network)),
                    environment,
                    attachments_root: Some(self.files_root.join("attachments")),
                },
            )
            .map(|(actor, handle)| (actor, handle, None, None, CancellationToken::new()))
        }
        .map_err(|_| SessionRuntimeError::Unavailable)?;
        self.runtime.spawn(actor.run());
        let runner = Arc::new(SessionRunner {
            handle,
            runtime: Arc::clone(&self.runtime),
            valid: AtomicBool::new(true),
            background,
            mcp_manager,
            mcp_cancel,
            session_id: id.clone(),
            provider: session.provider,
            image_support,
            attachments_root: self.files_root.join("attachments"),
        });
        runners.insert(id.clone(), Arc::clone(&runner));
        open_registry::register(&id);
        Ok(runner)
    }
}
#[expect(
    clippy::too_many_lines,
    reason = "the session tool list is built in one place so its dispatch order stays visible"
)]
pub(super) fn session_tool_runtime(
    store: &Store,
    session: &SessionRecord,
    wiring: ToolWiring<'_>,
) -> Result<SessionToolRuntime, SessionRuntimeError> {
    let project = store
        .load_project(&session.project_id)
        .map_err(|_| SessionRuntimeError::Unavailable)?
        .ok_or(SessionRuntimeError::Unavailable)?;
    let project_root = session_root(wiring.root, store, session)?;
    if project.kind == ProjectKind::Chat {
        return chat_tool_runtime(session, wiring, project_root);
    }
    let mcp_manager = mcp_wiring::default_manager_for_session(
        store,
        &wiring.vault,
        wiring.database_path,
        wiring.files_root,
        &project_root,
        &session.project_id,
    )?;
    let mcp_cancel = CancellationToken::new();
    let server_ids = mcp_wiring::enabled_http_server_ids(store)?;
    drop(mcp_wiring::spawn_background_refresh(
        &wiring.runtime,
        Arc::clone(&mcp_manager),
        server_ids,
        mcp_cancel.clone(),
    ));
    let root = wiring.root;
    let guard =
        PathGuard::new(project_root.clone()).map_err(|_| SessionRuntimeError::Unavailable)?;
    let mode = Arc::new(Mutex::new(session.mode));
    let environment: Arc<dyn tether_engine::EnvironmentSource> = Arc::new(LiveEnvironment::new(
        wiring.database_path,
        wiring.files_root,
        session.project_id.clone(),
        Some(session.id.clone()),
        Some(&project_root),
        Arc::clone(&mode),
    ));
    let blob_root = root
        .parent()
        .ok_or(SessionRuntimeError::Unavailable)?
        .join("blobs");
    let blobs = BlobStore::open(blob_root).map_err(|_| SessionRuntimeError::Unavailable)?;
    let session_store =
        Store::open(wiring.database_path).map_err(|_| SessionRuntimeError::Unavailable)?;
    let knowledge_store =
        Store::open(wiring.database_path).map_err(|_| SessionRuntimeError::Unavailable)?;
    let catalog_database = wiring.database_path.to_owned();
    let catalog_project_root = project_root.clone();
    let catalog_files_root = wiring.files_root.to_owned();
    let catalog_project_id = session.project_id.clone();
    let catalog_source: SkillCatalogSource = Arc::new(move || {
        let catalog_store = Store::open(&catalog_database)
            .map_err(|_| "could not open the skill catalog store".to_owned())?;
        skill_catalog(
            &catalog_store,
            Some(&catalog_project_root),
            &catalog_files_root,
            &catalog_project_id,
        )
        .map_err(|_| "could not discover skills".to_owned())
    });
    let background = Arc::new(tether_engine::BackgroundProcesses::new(
        session.id.clone(),
        Arc::clone(&wiring.sink),
    ));
    let git_handler = git_tool_handler(store, session, &project_root, &wiring)?;
    let run_tools = Arc::new(
        crate::executors::session_run_tools(
            wiring.database_path,
            &project_root,
            &session.project_id,
        )
        .map_err(|_| SessionRuntimeError::Unavailable)?
        .with_background_manager(Arc::clone(&background)),
    );
    let run_linter: Arc<dyn tether_quality::LinterRunner> =
        Arc::new(tether_quality::SandboxLinterRunner::new(run_tools.clone()));
    let mut handlers: Vec<Arc<dyn tether_engine::ToolHandler>> = vec![
        run_tools,
        Arc::new(tether_engine::SessionTools::with_blobs(
            wiring.approver.questions(),
            Arc::new(Mutex::new(session_store)),
            blobs.clone(),
        )),
    ];
    handlers.extend(git_handler);
    handlers.extend(ci_tool_handler(store, session, &project_root, &wiring)?);
    handlers.push(Arc::new(tether_engine::McpToolsHandler::new(Arc::clone(
        &mcp_manager,
    ))));
    handlers.push(mcp_wiring::mcp_add_handler(
        &wiring,
        Arc::clone(&mcp_manager),
        &project_root,
        &session.project_id,
    ));
    handlers.push(Arc::new(
        tether_engine::WebTools::new().map_err(|_| SessionRuntimeError::Unavailable)?,
    ));
    if let Some(handler) = google_handler(&wiring.vault) {
        handlers.push(handler);
    }
    handlers.push(Arc::new(
        tether_engine::KnowledgeTools::new(
            catalog_source,
            wiring.files_root.join("skills"),
            wiring.files_root.join("memory"),
            wiring.files_root.join("memory").join("vault"),
            Arc::new(Mutex::new(knowledge_store)),
        )
        .with_project_skills(project_root.clone()),
    ));
    handlers.push(skill_install_tool::SkillInstallTool::from_wiring(
        &wiring,
        Some(session.project_id.as_str().to_owned()),
    )?);
    handlers.push(artifact_source::handler(&wiring, session)?);
    handlers.push(Arc::new(tether_engine::ProcessTools::new(Arc::clone(
        &background,
    ))));
    handlers.push(Arc::new(tether_engine::EnvironmentTool::new(Arc::clone(
        &environment,
    ))));
    let approver_dyn: Arc<dyn tether_engine::Approver> = wiring.approver;
    Ok(SessionToolRuntime {
        tools: ToolRuntime {
            guard,
            blobs,
            approver: approver_dyn,
            mode,
            handlers,
            linter: Some(run_linter),
        },
        background,
        environment,
        mcp_manager: Some(mcp_manager),
        mcp_cancel,
    })
}
pub(super) fn skill_catalog(
    store: &Store,
    project_root: Option<&Path>,
    files_root: &Path,
    project_id: &tether_types::ProjectId,
) -> Result<SkillsCatalog, SessionRuntimeError> {
    let trusted = store
        .is_project_trusted(project_id)
        .map_err(|_| SessionRuntimeError::Unavailable)?;
    let mut catalog = SkillsCatalog::discover(DiscoverInput {
        project_root,
        project_trusted: trusted,
        user_dir: &files_root.join("skills"),
        bundled: &crate::skills_bundled::bundled_skills(files_root),
    });
    for name in store
        .disabled_skills()
        .map_err(|_| SessionRuntimeError::Unavailable)?
    {
        catalog.set_disabled(&name, true);
    }
    Ok(catalog)
}

/// Builds the git tool handler for every project workspace.
fn git_tool_handler(
    store: &Store,
    session: &SessionRecord,
    project_root: &Path,
    wiring: &ToolWiring<'_>,
) -> Result<Option<Arc<dyn tether_engine::ToolHandler>>, SessionRuntimeError> {
    let remote = store
        .project_remote(&session.project_id)
        .map_err(|_| SessionRuntimeError::Unavailable)?;
    let remote_url = current_project_remote(store, project_root, &session.project_id)
        .map_err(|_| SessionRuntimeError::Unavailable)?;
    let git_runtime = crate::GitRuntime::new(
        wiring.database_path.to_string_lossy().as_ref(),
        wiring.root.to_string_lossy().as_ref(),
        Arc::clone(&wiring.vault),
    )
    .map_err(|_| SessionRuntimeError::Unavailable)?;
    let github_owner = store
        .git_identity()
        .map_err(|_| SessionRuntimeError::Unavailable)?
        .and_then(|identity| identity.login);
    Ok(Some(crate::git::GitRuntime::tool_handler(
        &git_runtime,
        session.project_id.clone(),
        remote_url,
        remote.and_then(|value| value.default_branch),
        github_owner,
    )))
}

fn ci_tool_handler(
    store: &Store,
    session: &SessionRecord,
    project_root: &Path,
    wiring: &ToolWiring<'_>,
) -> Result<Option<Arc<dyn tether_engine::ToolHandler>>, SessionRuntimeError> {
    let remote = store
        .project_remote(&session.project_id)
        .map_err(|_| SessionRuntimeError::Unavailable)?;
    let Some(remote_url) = current_project_remote(store, project_root, &session.project_id)
        .map_err(|_| SessionRuntimeError::Unavailable)?
    else {
        return Ok(None);
    };
    if tether_vcs::parse_github_url(&remote_url).is_none()
        || tether_vcs::Repo::open(project_root).is_err()
    {
        return Ok(None);
    }
    let runtime = crate::CiRuntime::new(
        wiring.database_path.to_string_lossy().as_ref(),
        wiring.root.to_string_lossy().as_ref(),
        Arc::clone(&wiring.vault),
    )
    .map_err(|_| SessionRuntimeError::Unavailable)?;
    let branch = tether_vcs::Repo::open(project_root)
        .ok()
        .and_then(|repo| repo.current_branch().ok().flatten())
        .or_else(|| remote.and_then(|value| value.default_branch))
        .unwrap_or_else(|| "main".into());
    Ok(Some(crate::ci::CiRuntime::tool_handler(
        runtime,
        session.project_id.clone(),
        branch,
    )))
}
