//! Project-scoped skill paths and writes.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};
use tether_providers::ToolSpec;
use tether_skills::{SkillSource, SkillsCatalog};
use tether_workspace::PathGuard;

use super::support::{string, valid_skill_name, write_user_file};
use super::{KnowledgeTools, SKILL_MANAGE, SKILL_VIEW, SKILLS_LIST, spec};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SkillScope {
    User,
    Project,
}

impl SkillScope {
    pub(super) const fn is_project(self) -> bool {
        matches!(self, Self::Project)
    }
}

pub(super) fn skill_specs(include_project_scope: bool) -> Vec<ToolSpec> {
    vec![
        spec(
            SKILLS_LIST,
            "List available skills and their descriptions.",
            &json!({}),
            &[],
        ),
        spec(
            SKILL_VIEW,
            "Load a skill body or one of its reference files when its instructions are needed.",
            &json!({"name":"string","file":"string"}),
            &["name"],
        ),
        spec(
            SKILL_MANAGE,
            if include_project_scope {
                "Create, patch, or delete a user or project skill. scope defaults to user; project writes the current project's .tether/skills folder. create without file writes SKILL.md: content must be a full file starting with a --- frontmatter block containing name (the skill name, lowercase letters, digits, hyphens, at most 64 characters) and description (what it does and when to use it, at most 1,024 characters), followed by Markdown instructions. create with file adds a reference or script such as references/guide.md or scripts/run.sh; patch replaces exact old with new; delete removes the skill or the named file."
            } else {
                "Create, patch, or delete a user skill. create without file writes SKILL.md: content must be a full file starting with a --- frontmatter block containing name (the skill name, lowercase letters, digits, hyphens, at most 64 characters) and description (what it does and when to use it, at most 1,024 characters), followed by Markdown instructions. create with file adds a reference or script such as references/guide.md or scripts/run.sh; patch replaces exact old with new; delete removes the skill or the named file."
            },
            &if include_project_scope {
                json!({"action":"string","name":"string","content":"string","old":"string","new":"string","file":"string","scope":"string"})
            } else {
                json!({"action":"string","name":"string","content":"string","old":"string","new":"string","file":"string"})
            },
            &["action", "name"],
        ),
    ]
}

pub(super) fn skill_target(action: &str, name: &str, scope: SkillScope, detail: &str) -> String {
    let suffix = if scope.is_project() {
        if detail.is_empty() {
            " (project)".into()
        } else {
            format!(" (project, {detail})")
        }
    } else if detail.is_empty() {
        String::new()
    } else {
        format!(" ({detail})")
    };
    format!("skill {action} {name}{suffix}")
}

impl KnowledgeTools {
    /// Adds the workspace used for project-scoped skill writes.
    #[must_use]
    pub fn with_project_skills(mut self, workspace_root: PathBuf) -> Self {
        self.project_root = Some(workspace_root);
        self
    }

    pub(super) fn project_root(&self) -> Result<&Path, String> {
        self.project_root
            .as_deref()
            .ok_or_else(|| "project skills need a project session".into())
    }

    pub(super) fn ensure_project_name_available(
        catalog: &SkillsCatalog,
        name: &str,
        action: &str,
        file: Option<&str>,
    ) -> Result<(), String> {
        if action == "create"
            && file.is_none()
            && catalog
                .listed()
                .iter()
                .any(|skill| skill.name == name && skill.source == SkillSource::Project)
        {
            return Err("skill already exists".into());
        }
        Ok(())
    }

    pub(super) fn read_project_file(
        &self,
        name: &str,
        file: Option<&str>,
    ) -> Result<String, String> {
        let target = self.project_target(name, file, false)?;
        fs::read_to_string(target).map_err(|error| error.to_string())
    }

    pub(super) fn validate_project_target(
        &self,
        name: &str,
        file: Option<&str>,
        skill_directory: bool,
    ) -> Result<(), String> {
        self.project_target(name, file, skill_directory).map(|_| ())
    }

    pub(super) fn write_project_file(
        &self,
        name: &str,
        file: Option<&str>,
        content: &str,
    ) -> Result<(), String> {
        let target = self.project_target(name, file, false)?;
        ensure_project_parent(
            self.project_root()?,
            target.parent().ok_or("invalid skill path")?,
        )?;
        let target = self.project_target(name, file, false)?;
        write_user_file(&target, content)
    }

    pub(super) fn delete_project_file(&self, name: &str, file: Option<&str>) -> Result<(), String> {
        let target = self.project_target(name, file, file.is_none())?;
        if file.is_some() {
            fs::remove_file(target).map_err(|error| error.to_string())
        } else {
            fs::remove_dir_all(target).map_err(|error| error.to_string())
        }
    }

    pub(super) fn patch_project_file(
        &self,
        name: &str,
        file: Option<&str>,
        payload: &Value,
    ) -> Result<(), String> {
        let current = self.read_project_file(name, file)?;
        let patched = current.replacen(string(payload, "old")?, string(payload, "new")?, 1);
        if current == patched {
            return Err("old text was not found".into());
        }
        self.write_project_file(name, file, &patched)
    }

    fn project_target(
        &self,
        name: &str,
        file: Option<&str>,
        skill_directory: bool,
    ) -> Result<PathBuf, String> {
        let root = self.project_root()?;
        let guard =
            PathGuard::new(root).map_err(|error| format!("unsafe project skill path: {error}"))?;
        let relative = project_relative(name, file, skill_directory)?;
        guard
            .resolve(relative)
            .map_err(|error| format!("unsafe project skill path: {error}"))
    }
}

pub(super) fn parse_scope(value: &Value, has_project_root: bool) -> Result<SkillScope, String> {
    let Some(scope) = value.get("scope") else {
        return Ok(SkillScope::User);
    };
    match scope.as_str() {
        Some("user") => Ok(SkillScope::User),
        Some("project") if has_project_root => Ok(SkillScope::Project),
        Some("project") => Err("project skills need a project session".into()),
        _ => Err("scope must be user or project".into()),
    }
}

pub(super) fn project_result_is_loaded(catalog: &SkillsCatalog, name: &str) -> bool {
    catalog
        .listed()
        .iter()
        .any(|skill| skill.name == name && skill.source == SkillSource::Project)
}

fn project_relative(
    name: &str,
    file: Option<&str>,
    skill_directory: bool,
) -> Result<PathBuf, String> {
    valid_skill_name(name)?;
    let relative = if skill_directory {
        PathBuf::from(".tether/skills").join(name)
    } else {
        let file = file.map_or_else(|| PathBuf::from("SKILL.md"), PathBuf::from);
        PathBuf::from(".tether/skills").join(name).join(file)
    };
    if relative
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("invalid skill path".into());
    }
    if file.is_some()
        && !matches!(
            relative.components().nth(3),
            Some(Component::Normal(folder))
                if ["references", "templates", "scripts", "assets"]
                    .contains(&folder.to_string_lossy().as_ref())
        )
    {
        return Err("reference file must be under an allowed folder".into());
    }
    Ok(relative)
}

fn ensure_project_parent(root: &Path, parent: &Path) -> Result<(), String> {
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let canonical_root = fs::canonicalize(root).map_err(|error| error.to_string())?;
    let canonical_parent = fs::canonicalize(parent).map_err(|error| error.to_string())?;
    if !canonical_parent.starts_with(&canonical_root) {
        return Err("project skill path leaves the workspace".into());
    }
    PathGuard::new(root)
        .and_then(|guard| {
            let relative = canonical_parent
                .strip_prefix(&canonical_root)
                .map_err(|_| std::io::Error::other("project skill path leaves the workspace"))?;
            guard.resolve(relative).map(|_| ())
        })
        .map_err(|error| format!("unsafe project skill path: {error}"))
}
