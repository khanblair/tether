use super::skill_specs;
use super::support::vault_error;
use super::{KnowledgeTools, MEMORY};
use crate::PrepareContext;
use crate::ToolHandler;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tether_memory::vault::VaultError;
use tether_skills::{DiscoverInput, SkillsCatalog};
use tether_store::Store;
use tether_workspace::PathGuard;

#[test]
fn skill_manage_describes_the_agent_skills_file_format() {
    let description = skill_specs(false)
        .into_iter()
        .find(|spec| spec.name == "skill_manage")
        .map(|spec| spec.description)
        .unwrap();

    assert!(description.contains("name"));
    assert!(description.contains("description"));
    assert!(description.contains("SKILL.md"));
    assert!(description.chars().count() < 600);
}

#[test]
fn project_scope_is_only_exposed_to_project_sessions() {
    let chat = skill_specs(false)
        .into_iter()
        .find(|spec| spec.name == "skill_manage")
        .unwrap();
    assert!(!chat.description.contains("scope"));
    assert!(!chat.input_schema_json.contains("scope"));

    let project = skill_specs(true)
        .into_iter()
        .find(|spec| spec.name == "skill_manage")
        .unwrap();
    assert!(project.description.contains("scope"));
    assert!(project.input_schema_json.contains("scope"));
}

fn knowledge_tools() -> (KnowledgeTools, PathBuf) {
    let root = std::env::temp_dir().join(format!("tether-knowledge-{}", std::process::id()));
    let user_dir = root.join("skills");
    let source_dir = user_dir.clone();
    let source: super::SkillCatalogSource = Arc::new(move || {
        Ok(SkillsCatalog::discover(DiscoverInput {
            project_root: None,
            project_trusted: false,
            user_dir: &source_dir,
            bundled: &[],
        }))
    });
    let tools = KnowledgeTools::new(
        source,
        user_dir,
        root.join("memory"),
        root.join("vault"),
        Arc::new(Mutex::new(Store::open_in_memory().unwrap())),
    );
    (tools, root)
}

#[test]
fn plan_blocks_only_knowledge_writes() {
    let (tools, root) = knowledge_tools();
    let guard_root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(guard_root.path()).unwrap();
    let context = PrepareContext { guard: &guard };
    let calls = [
        (
            MEMORY,
            r#"{"target":"memory","action":"add","entry":"fact"}"#,
            true,
        ),
        (
            "vault_write",
            r#"{"path":"Note.md","content":"text"}"#,
            true,
        ),
        (
            "vault_append",
            r#"{"path":"Note.md","content":"text"}"#,
            true,
        ),
        ("vault_search", r#"{"query":"fact"}"#, false),
        ("vault_read", r#"{"path":"Note.md"}"#, false),
        ("session_search", r#"{"query":"fact"}"#, false),
        ("skills_list", "{}", false),
    ];
    for (name, arguments, blocked) in calls {
        let call = tools.prepare(name, arguments, &context).unwrap();
        assert_eq!(tools.blocks_in_plan(&call), blocked, "{name}");
    }
    assert!(root.join("vault/index.md").is_file());
    assert!(root.join("vault/log.md").is_file());
}

#[test]
fn vault_map_defaults_to_the_seeded_index() {
    let (tools, _root) = knowledge_tools();
    let guard_root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(guard_root.path()).unwrap();
    let call = tools
        .prepare(
            "vault_map",
            r#"{"depth":1}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    assert_eq!(call.target, "index.md");
    assert!(!tools.blocks_in_plan(&call));
}

#[test]
fn vault_errors_are_actionable() {
    assert_eq!(
        vault_error(&VaultError::AppendOnly),
        "log.md is append-only: use vault_append to add to it"
    );
    assert_eq!(
        vault_error(&VaultError::UnsafeContent),
        "the note was rejected because it looks like a prompt injection or a secret"
    );
}

/// Knowledge tools whose skill write approval is off, so skill writes are direct.
fn tools_without_skill_approval(root: &std::path::Path) -> KnowledgeTools {
    let user_dir = root.join("skills");
    std::fs::create_dir_all(&user_dir).unwrap();
    let source_dir = user_dir.clone();
    let source: super::SkillCatalogSource = Arc::new(move || {
        Ok(SkillsCatalog::discover(DiscoverInput {
            project_root: None,
            project_trusted: false,
            user_dir: &source_dir,
            bundled: &[],
        }))
    });
    let store = Store::open_in_memory().unwrap();
    store
        .set_write_approval("skill_write_approval", false)
        .unwrap();
    KnowledgeTools::new(
        source,
        user_dir,
        root.join("memory"),
        root.join("vault"),
        Arc::new(Mutex::new(store)),
    )
}

#[test]
fn memory_vault_and_skill_writes_are_state_writes_that_plan_blocks() {
    let root = tempfile::tempdir().unwrap();
    let tools = tools_without_skill_approval(root.path());
    let guard = PathGuard::new(root.path()).unwrap();
    let context = PrepareContext { guard: &guard };
    let calls = [
        (
            MEMORY,
            r#"{"target":"memory","action":"add","entry":"fact"}"#,
        ),
        ("vault_write", r#"{"path":"Note.md","content":"text"}"#),
        ("vault_append", r#"{"path":"Note.md","content":"text"}"#),
        (
            "skill_manage",
            r#"{"action":"create","name":"demo-skill","content":"---\nname: demo-skill\ndescription: Demo.\n---\nBody"}"#,
        ),
    ];
    for (name, arguments) in calls {
        let call = tools.prepare(name, arguments, &context).unwrap();
        assert_eq!(
            call.effect,
            crate::permissions::Effect::StateWrite,
            "{name}"
        );
        let request = crate::permissions::PermissionRequest {
            tool: name,
            target: &call.target,
            executor: None,
        };
        let decision = crate::permissions::decide(
            tether_types::PermissionMode::Plan,
            call.effect,
            &[],
            request,
        );
        assert!(
            matches!(decision, crate::permissions::Decision::Block { .. }),
            "{name}"
        );
    }
}
