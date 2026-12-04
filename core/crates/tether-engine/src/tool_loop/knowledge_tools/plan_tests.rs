use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, atomic::AtomicUsize};

use tether_store::Store;
use tether_types::{ModelRef, PermissionMode, Provider, ToolCallId};
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use super::KnowledgeTools;
use super::tests::DeniedSkillProvider;
use crate::{ToolLoop, ToolLoopContext};

fn knowledge_handler(root: &Path, database: &Path, user_dir: &Path) -> KnowledgeTools {
    let source_dir = user_dir.to_owned();
    let source: super::SkillCatalogSource = Arc::new(move || {
        Ok(tether_skills::SkillsCatalog::discover(
            tether_skills::DiscoverInput {
                project_root: None,
                project_trusted: false,
                user_dir: &source_dir,
                bundled: &[],
            },
        ))
    });
    KnowledgeTools::new(
        source,
        user_dir.to_owned(),
        root.join("memory"),
        root.join("vault"),
        Arc::new(Mutex::new(Store::open(database).unwrap())),
    )
}

fn create_plan_session(store: &mut Store) -> tether_store::SessionRecord {
    let project = store.create_project("Project", 1).unwrap();
    store
        .create_session(
            &project.id,
            &ModelRef {
                provider: Provider::Anthropic,
                model_id: "test-model".into(),
            },
            PermissionMode::Plan,
            1,
        )
        .unwrap()
}

#[tokio::test]
async fn plan_mode_stages_no_skill_change_for_a_blocked_skill_write() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("tether.db");
    let mut store = Store::open(&database).unwrap();
    let user_dir = directory.path().join("skills");
    fs::create_dir_all(&user_dir).unwrap();
    let session = create_plan_session(&mut store);
    let tools = knowledge_handler(directory.path(), &database, &user_dir);
    let guard = PathGuard::new(directory.path()).unwrap();
    let blobs = tether_store::BlobStore::open(directory.path().join("blobs")).unwrap();
    let loop_runner = ToolLoop::with_handlers(guard, vec![Arc::new(tools)]).unwrap();
    let deny = |_: &str, _: &str| false;
    let mode = || PermissionMode::Plan;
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
            tether_providers::ChatRequest {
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
    let staged = store
        .skill_change_diff(&session.id, &ToolCallId::new("skill-call"))
        .unwrap();
    assert_eq!(staged, None);
    assert!(!user_dir.join("denied").exists());
}
