use std::fs;
use std::sync::{Arc, Mutex};

use serde_json::json;
use tether_store::Store;
use tether_workspace::PathGuard;

use super::KnowledgeTools;
use super::tests::{execute, handler_fixture, live_source, write_skill};
use crate::{PrepareContext, ToolHandler};

const CONTENT: &str = "---\nname: project-skill\ndescription: Project skill\n---\nProject body";

fn project_fixture(
    trusted: bool,
) -> (
    tempfile::TempDir,
    std::path::PathBuf,
    std::path::PathBuf,
    KnowledgeTools,
    PathGuard,
) {
    let directory = tempfile::tempdir().unwrap();
    let workspace = directory.path().join("workspace");
    let user_dir = directory.path().join("user-skills");
    fs::create_dir_all(&workspace).unwrap();
    fs::create_dir_all(&user_dir).unwrap();
    let database = directory.path().join("tether.db");
    let mut store = Store::open(&database).unwrap();
    let project = store.create_project("Project", 1).unwrap();
    if trusted {
        store.trust_project(&project.id, 2).unwrap();
    }
    let tools = KnowledgeTools::new(
        live_source(&database, &user_dir, Some(&workspace), Some(&project.id)),
        user_dir.clone(),
        directory.path().join("memory"),
        directory.path().join("vault"),
        Arc::new(Mutex::new(store)),
    )
    .with_project_skills(workspace.clone());
    let guard = PathGuard::new(directory.path()).unwrap();
    (directory, workspace, user_dir, tools, guard)
}

fn project_create(
    tools: &KnowledgeTools,
    guard: &PathGuard,
) -> Result<crate::PreparedCall, String> {
    tools.prepare(
        "skill_manage",
        &json!({"action":"create","name":"project-skill","content":CONTENT,"scope":"project"})
            .to_string(),
        &PrepareContext { guard },
    )
}

fn project_reference_create(
    tools: &KnowledgeTools,
    guard: &PathGuard,
    file: &str,
) -> Result<crate::PreparedCall, String> {
    tools.prepare(
        "skill_manage",
        &json!({"action":"create","name":"project-skill","content":"Reference body","file":file,"scope":"project"}).to_string(),
        &PrepareContext { guard },
    )
}

#[tokio::test]
async fn project_create_writes_only_the_project_skill_folder() {
    let (directory, workspace, user_dir, tools, guard) = project_fixture(true);

    execute(&tools, project_create(&tools, &guard).unwrap(), &guard)
        .await
        .unwrap();

    assert_eq!(
        fs::read_to_string(workspace.join(".tether/skills/project-skill/SKILL.md")).unwrap(),
        CONTENT
    );
    assert!(!user_dir.join("project-skill").exists());
    assert!(directory.path().join("user-skills").is_dir());
}

#[tokio::test]
async fn project_patch_and_delete_leave_the_user_copy_untouched() {
    let (_directory, workspace, user_dir, tools, guard) = project_fixture(true);
    write_skill(&user_dir, "project-skill");
    fs::create_dir_all(workspace.join(".tether/skills/project-skill")).unwrap();
    fs::write(
        workspace.join(".tether/skills/project-skill/SKILL.md"),
        CONTENT,
    )
    .unwrap();

    let patch = tools
        .prepare(
            "skill_manage",
            &json!({"action":"patch","name":"project-skill","old":"Project body","new":"Changed project body","scope":"project"}).to_string(),
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    execute(&tools, patch, &guard).await.unwrap();
    assert!(
        fs::read_to_string(workspace.join(".tether/skills/project-skill/SKILL.md"))
            .unwrap()
            .contains("Changed project body")
    );
    assert!(
        fs::read_to_string(user_dir.join("project-skill/SKILL.md"))
            .unwrap()
            .contains("Body of project-skill")
    );

    let delete = tools
        .prepare(
            "skill_manage",
            &json!({"action":"delete","name":"project-skill","scope":"project"}).to_string(),
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    execute(&tools, delete, &guard).await.unwrap();
    assert!(!workspace.join(".tether/skills/project-skill").exists());
    assert!(user_dir.join("project-skill/SKILL.md").is_file());
}

#[tokio::test]
async fn chat_scope_is_rejected_and_does_not_write() {
    let (directory, tools, guard) = handler_fixture(None, None);
    let result = tools.prepare(
        "skill_manage",
        &json!({"action":"create","name":"project-skill","content":CONTENT,"scope":"project"})
            .to_string(),
        &PrepareContext { guard: &guard },
    );
    assert_eq!(result.unwrap_err(), "project skills need a project session");
    assert!(!directory.path().join("skills/project-skill").exists());
    let spec = tools
        .specs()
        .into_iter()
        .find(|spec| spec.name == "skill_manage")
        .unwrap();
    assert!(!spec.input_schema_json.contains("scope"));
}

#[test]
fn project_scope_target_effect_and_plan_block_are_explicit() {
    let (_directory, _workspace, _user_dir, tools, guard) = project_fixture(true);
    let call = project_create(&tools, &guard).unwrap();
    assert_eq!(
        call.target,
        "skill create project-skill (project, +5 lines)"
    );
    assert!(call.display_target().contains(&call.target));
    assert_eq!(call.effect, crate::permissions::Effect::ProtectedEdit);
    assert!(
        call.display_target()
            .contains("changes how the agent behaves")
    );
    assert!(tools.blocks_in_plan(&call));
}

#[test]
fn project_create_rejects_an_existing_trusted_project_skill() {
    let (_directory, workspace, _user_dir, tools, guard) = project_fixture(true);
    fs::create_dir_all(workspace.join(".tether/skills/project-skill")).unwrap();
    fs::write(
        workspace.join(".tether/skills/project-skill/SKILL.md"),
        CONTENT,
    )
    .unwrap();
    assert_eq!(
        project_create(&tools, &guard).unwrap_err(),
        "skill already exists"
    );
}

#[tokio::test]
async fn project_create_adds_a_reference_to_an_existing_trusted_project_skill() {
    let (_directory, workspace, _user_dir, tools, guard) = project_fixture(true);
    fs::create_dir_all(workspace.join(".tether/skills/project-skill")).unwrap();
    fs::write(
        workspace.join(".tether/skills/project-skill/SKILL.md"),
        CONTENT,
    )
    .unwrap();

    let call = project_reference_create(&tools, &guard, "references/guide.md").unwrap();
    execute(&tools, call, &guard).await.unwrap();

    assert_eq!(
        fs::read_to_string(workspace.join(".tether/skills/project-skill/references/guide.md"))
            .unwrap(),
        "Reference body"
    );
}

#[test]
fn project_create_rejects_a_reference_outside_an_existing_skill() {
    let (_directory, workspace, _user_dir, tools, guard) = project_fixture(true);
    fs::create_dir_all(workspace.join(".tether/skills/project-skill")).unwrap();
    fs::write(
        workspace.join(".tether/skills/project-skill/SKILL.md"),
        CONTENT,
    )
    .unwrap();

    let error = project_reference_create(&tools, &guard, "../x").unwrap_err();

    assert_eq!(error, "invalid skill path");
    assert!(!workspace.join(".tether/skills/x").exists());
}

#[tokio::test]
async fn project_result_mentions_trust_only_when_needed() {
    let (_directory, workspace, _user_dir, untrusted, guard) = project_fixture(false);
    let result = execute(
        &untrusted,
        project_create(&untrusted, &guard).unwrap(),
        &guard,
    )
    .await
    .unwrap();
    assert!(result.contains("(project)"));
    assert!(result.contains("loads after the person trusts this project"));
    assert!(
        workspace
            .join(".tether/skills/project-skill/SKILL.md")
            .is_file()
    );

    let (_directory, _workspace, _user_dir, trusted, guard) = project_fixture(true);
    let result = execute(&trusted, project_create(&trusted, &guard).unwrap(), &guard)
        .await
        .unwrap();
    assert!(result.contains("(project)"));
    assert!(!result.contains("loads after the person trusts this project"));
}

#[cfg(unix)]
mod symlink_tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn symlinked_tether_is_rejected_without_writing_outside() {
        let (directory, workspace, _user_dir, tools, guard) = project_fixture(true);
        let outside = directory.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        symlink(&outside, workspace.join(".tether")).unwrap();

        assert!(project_create(&tools, &guard).is_err());
        assert!(!outside.join("skills/project-skill/SKILL.md").exists());
    }

    #[test]
    fn symlinked_project_skills_folder_is_rejected_without_writing_outside() {
        let (directory, workspace, _user_dir, tools, guard) = project_fixture(true);
        let outside = directory.path().join("outside");
        fs::create_dir_all(workspace.join(".tether")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        symlink(&outside, workspace.join(".tether/skills")).unwrap();

        assert!(project_create(&tools, &guard).is_err());
        assert!(!outside.join("project-skill/SKILL.md").exists());
    }

    #[test]
    fn symlinked_project_skill_folder_is_rejected_without_writing_outside() {
        let (directory, workspace, _user_dir, tools, guard) = project_fixture(true);
        let outside = directory.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::create_dir_all(workspace.join(".tether/skills")).unwrap();
        symlink(&outside, workspace.join(".tether/skills/project-skill")).unwrap();

        assert!(project_create(&tools, &guard).is_err());
        assert!(!outside.join("SKILL.md").exists());
    }
}

#[tokio::test]
async fn the_default_scope_is_user_and_a_user_skill_can_be_deleted() {
    let (directory, tools, guard) = handler_fixture(None, None);
    let user_skill = directory.path().join("skills/project-skill");
    let create = tools
        .prepare(
            "skill_manage",
            &json!({"action":"create","name":"project-skill","content":CONTENT}).to_string(),
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    assert_eq!(create.target, "skill create project-skill (+5 lines)");
    execute(&tools, create, &guard).await.unwrap();
    assert!(user_skill.join("SKILL.md").is_file());

    let delete = tools
        .prepare(
            "skill_manage",
            &json!({"action":"delete","name":"project-skill"}).to_string(),
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    assert_eq!(delete.target, "skill delete project-skill");
    execute(&tools, delete, &guard).await.unwrap();

    assert!(!user_skill.exists());
}
