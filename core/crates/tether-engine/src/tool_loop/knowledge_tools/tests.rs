use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::json;
use tether_skills::{DiscoverInput, SkillsCatalog};
use tether_store::Store;
use tether_types::{SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use super::super::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler};
use super::KnowledgeTools;

fn live_source(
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

fn handler_fixture(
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

fn write_skill(root: &Path, name: &str) {
    let folder = root.join(name);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: Test skill\n---\nBody of {name}"),
    )
    .unwrap();
}

async fn execute(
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
