#![expect(
    clippy::excessive_nesting,
    reason = "scripted tool responses keep provider and approval order visible"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use serde_json::json;
use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ProviderError, StopReason, StreamEvent,
};
use tether_skills::{DiscoverInput, SkillsCatalog};
use tether_store::Store;
use tether_types::{ModelRef, PermissionMode, Provider, SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::super::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler};
use super::KnowledgeTools;
use crate::{ToolLoop, ToolLoopContext};

pub(super) fn live_source(
    database: &Path,
    user_dir: &Path,
    project_root: Option<&Path>,
    project_id: Option<&tether_types::ProjectId>,
) -> super::super::super::SkillCatalogSource {
    let database = database.to_owned();
    let user_dir = user_dir.to_owned();
    let project_root = project_root.map(Path::to_owned);
    let project_id = project_id.cloned();
    Arc::new(move || {
        let store = Store::open(&database).map_err(|error| error.to_string())?;
        let trusted = project_id
            .as_ref()
            .is_some_and(|id| store.is_project_trusted(id).unwrap_or(false));
        let mut catalog = SkillsCatalog::discover(DiscoverInput {
            project_root: project_root.as_deref(),
            project_trusted: trusted,
            user_dir: &user_dir,
            bundled: &[],
        });
        for name in store.disabled_skills().map_err(|error| error.to_string())? {
            catalog.set_disabled(&name, true);
        }
        Ok(catalog)
    })
}

pub(super) fn handler_fixture(
    project_root: Option<&Path>,
    project_id: Option<&tether_types::ProjectId>,
) -> (tempfile::TempDir, KnowledgeTools, PathGuard) {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("tether.db");
    let store = Store::open(&database).unwrap();
    let user_dir = directory.path().join("skills");
    fs::create_dir_all(&user_dir).unwrap();
    let source = live_source(&database, &user_dir, project_root, project_id);
    let tools = KnowledgeTools::new(
        source,
        user_dir,
        directory.path().join("memory"),
        directory.path().join("vault"),
        Arc::new(Mutex::new(store)),
    );
    let guard = PathGuard::new(directory.path()).unwrap();
    (directory, tools, guard)
}

pub(super) fn write_skill(root: &Path, name: &str) {
    let folder = root.join(name);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: Test skill\n---\nBody of {name}"),
    )
    .unwrap();
}

pub(super) async fn execute(
    tools: &KnowledgeTools,
    call: PreparedCall,
    guard: &PathGuard,
) -> Result<String, String> {
    let session_id = SessionId::new("session");
    let call_id = ToolCallId::new("call");
    let mut before_edit = |_paths: &[PathBuf]| Ok(());
    tools
        .execute(
            call,
            ExecuteContext {
                session_id: &session_id,
                tool_call_id: &call_id,
                cancel: CancellationToken::new(),
                sink: None,
                guard,
                before_edit: &mut before_edit,
            },
        )
        .await
        .map(|output| output.text)
}

pub(super) struct DeniedSkillProvider(pub(super) AtomicUsize);

impl ChatProvider for DeniedSkillProvider {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
                let id = ToolCallId::new("skill-call");
                events
                    .send(StreamEvent::ToolCallStarted {
                        id: id.clone(),
                        name: "skill_manage".into(),
                    })
                    .await
                    .unwrap();
                events
                    .send(StreamEvent::ToolCallArgsDelta {
                        id: id.clone(),
                        json_fragment: r#"{"action":"create","name":"denied","content":"---\nname: denied\ndescription: denied\n---\nbody"}"#.into(),
                    })
                    .await
                    .unwrap();
                events
                    .send(StreamEvent::ToolCallFinished { id })
                    .await
                    .unwrap();
                events
                    .send(StreamEvent::Finished {
                        stop_reason: StopReason::ToolUse,
                    })
                    .await
                    .unwrap();
            } else {
                events
                    .send(StreamEvent::TextDelta {
                        text: "done".into(),
                    })
                    .await
                    .unwrap();
                events
                    .send(StreamEvent::Finished {
                        stop_reason: StopReason::EndTurn,
                    })
                    .await
                    .unwrap();
            }
            Ok(())
        })
    }
}

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "the test covers provider denial, staging cleanup, and a byte snapshot"
)]
async fn denying_skill_manage_leaves_the_skills_directory_byte_identical() {
    let (directory, tools, guard) = handler_fixture(None, None);
    let database = directory.path().join("tether.db");
    let mut store = Store::open(&database).unwrap();
    let project = store.create_project("Project", 1).unwrap();
    let session = store
        .create_session(
            &project.id,
            &ModelRef {
                provider: Provider::Anthropic,
                model_id: "test-model".into(),
            },
            PermissionMode::Ask,
            1,
        )
        .unwrap();
    let before = fs::read_dir(directory.path().join("skills"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    let blobs = tether_store::BlobStore::open(directory.path().join("blobs")).unwrap();
    let loop_runner = ToolLoop::with_handlers(guard.clone(), vec![Arc::new(tools)]).unwrap();
    let deny = |_: &str, _: &str| false;
    let mode = || PermissionMode::Ask;
    let mut context = ToolLoopContext {
        session_id: &session.id,
        store: &mut store,
        blobs: &blobs,
        cancel: CancellationToken::new(),
        approver: &deny,
        mode: &mode,
        sink: None,
    };
    loop_runner
        .run(
            Arc::new(DeniedSkillProvider(AtomicUsize::new(0))),
            ChatRequest {
                model_id: "test-model".into(),
                system: String::new(),
                messages: Vec::new(),
                tools: Vec::new(),
                max_output_tokens: 100,
                reasoning: None,
            },
            &mut context,
        )
        .await
        .unwrap();
    let after = fs::read_dir(directory.path().join("skills"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    assert_eq!(before, after);
    assert!(!directory.path().join("skills/denied").exists());
}

#[tokio::test]
async fn a_skill_added_after_construction_is_viewable_and_listed() {
    let (directory, tools, guard) = handler_fixture(None, None);
    write_skill(&directory.path().join("skills"), "late");

    let view = tools
        .prepare(
            "skill_view",
            &json!({"name":"late"}).to_string(),
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    assert_eq!(execute(&tools, view, &guard).await.unwrap(), "Body of late");
    let listed = tools
        .prepare("skills_list", "{}", &PrepareContext { guard: &guard })
        .unwrap();
    assert!(
        execute(&tools, listed, &guard)
            .await
            .unwrap()
            .contains("late [user]")
    );
}

#[tokio::test]
async fn a_created_skill_is_viewable_in_the_same_session() {
    let (directory, tools, guard) = handler_fixture(None, None);
    let content = "---\nname: created\ndescription: Created skill\n---\nCreated body";
    let create = tools
        .prepare(
            "skill_manage",
            &json!({"action":"create","name":"created","content":content}).to_string(),
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    execute(&tools, create, &guard).await.unwrap();
    let view = tools
        .prepare(
            "skill_view",
            &json!({"name":"created"}).to_string(),
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    assert_eq!(execute(&tools, view, &guard).await.unwrap(), "Created body");
    assert!(directory.path().join("skills/created/SKILL.md").is_file());
}

#[tokio::test]
async fn a_large_skill_body_returns_an_advisory_after_writing() {
    let (directory, tools, guard) = handler_fixture(None, None);
    let content = format!(
        "---\nname: large\ndescription: Large skill\n---\n{}",
        "body\n".repeat(5_000)
    );
    let create = tools
        .prepare(
            "skill_manage",
            &json!({"action":"create","name":"large","content":content}).to_string(),
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let result = execute(&tools, create, &guard).await.unwrap();
    assert!(result.contains("skill create completed: large"));
    assert!(result.contains("advisory"));
    assert!(directory.path().join("skills/large/SKILL.md").is_file());
}

#[tokio::test]
async fn deleted_and_disabled_skills_stop_loading() {
    let (directory, tools, guard) = handler_fixture(None, None);
    write_skill(&directory.path().join("skills"), "changing");
    let view = || {
        tools.prepare(
            "skill_view",
            &json!({"name":"changing"}).to_string(),
            &PrepareContext { guard: &guard },
        )
    };
    assert_eq!(
        execute(&tools, view().unwrap(), &guard).await.unwrap(),
        "Body of changing"
    );
    fs::remove_dir_all(directory.path().join("skills/changing")).unwrap();
    assert!(execute(&tools, view().unwrap(), &guard).await.is_err());

    write_skill(&directory.path().join("skills"), "changing");
    Store::open(&directory.path().join("tether.db"))
        .unwrap()
        .set_skill_enabled("changing", false)
        .unwrap();
    assert!(execute(&tools, view().unwrap(), &guard).await.is_err());
}

#[test]
fn higher_precedence_skill_added_after_construction_blocks_creation() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("tether.db");
    let mut store = Store::open(&database).unwrap();
    let project = store.create_project("Project", 1).unwrap();
    store.trust_project(&project.id, 2).unwrap();
    let project_root = directory.path().join("workspace");
    fs::create_dir_all(&project_root).unwrap();
    let user_dir = directory.path().join("skills");
    fs::create_dir_all(&user_dir).unwrap();
    let tools = KnowledgeTools::new(
        live_source(&database, &user_dir, Some(&project_root), Some(&project.id)),
        user_dir,
        directory.path().join("memory"),
        directory.path().join("vault"),
        Arc::new(Mutex::new(store)),
    );
    let guard = PathGuard::new(directory.path()).unwrap();
    fs::create_dir_all(project_root.join(".tether/skills/dupe")).unwrap();
    fs::write(
        project_root.join(".tether/skills/dupe/SKILL.md"),
        "---\nname: dupe\ndescription: Project skill\n---\nProject body",
    )
    .unwrap();
    let result = tools.prepare(
        "skill_manage",
        &json!({"action":"create","name":"dupe","content":"---\nname: dupe\ndescription: User skill\n---\nUser body"}).to_string(),
        &PrepareContext { guard: &guard },
    );
    assert_eq!(
        result.unwrap_err(),
        "a higher-precedence skill already has this name"
    );
}
