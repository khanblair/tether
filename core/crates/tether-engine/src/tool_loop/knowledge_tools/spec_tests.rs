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
    let description = skill_specs()
        .into_iter()
        .find(|spec| spec.name == "skill_manage")
        .map(|spec| spec.description)
        .unwrap();

    assert!(description.contains("name"));
    assert!(description.contains("description"));
    assert!(description.contains("SKILL.md"));
    assert!(description.chars().count() < 600);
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
