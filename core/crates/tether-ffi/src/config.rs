//! UniFFI access to global, project, and trust-aware configuration.

use std::fs;
use std::path::{Path, PathBuf};

use tether_engine::config::{self, ConfigIssue, ConfigOrigin, EffectiveConfig, SessionConfig};
use tether_store::project_dir;
use tether_types::ProjectId;

use crate::{ExecutorView, ModelRefView, ProjectRuntime, ProjectRuntimeError};

/// A configuration issue shown by the settings screen.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ConfigIssueView {
    /// Configuration key or file label.
    pub key: String,
    /// Plain explanation.
    pub message: String,
    /// One-based line, when available.
    pub line: Option<u32>,
    /// One-based column, when available.
    pub column: Option<u32>,
}

impl From<ConfigIssue> for ConfigIssueView {
    fn from(issue: ConfigIssue) -> Self {
        Self {
            key: issue.key,
            message: issue.message,
            line: issue.line.and_then(|value| u32::try_from(value).ok()),
            column: issue.column.and_then(|value| u32::try_from(value).ok()),
        }
    }
}

/// Effective project settings and the source of each setting.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EffectiveConfigView {
    /// Effective executor.
    pub executor_default: ExecutorView,
    /// Origin of the executor setting.
    pub executor_origin: String,
    /// Effective allowed programs.
    pub allowed_commands: Vec<String>,
    /// Origin of allowed programs.
    pub allowed_commands_origin: String,
    /// Quality values as `key=value` strings.
    pub quality: Vec<String>,
    /// Origin of quality values.
    pub quality_origin: String,
    /// Origin of each quality value as `key=origin` strings.
    pub quality_origins: Vec<String>,
    /// Effective model pair, when complete.
    pub model: Option<ModelRefView>,
    /// Origin of the model pair.
    pub model_origin: String,
}

/// Project skill presence and trust state for the approval prompt.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ProjectSkillTrustView {
    /// Whether either project skill folder contains skill directories.
    pub has_project_skills: bool,
    /// Whether project-controlled skills are trusted.
    pub trusted: bool,
    /// Valid project skill names found in either project skill folder.
    pub skill_names: Vec<String>,
}

#[uniffi::export]
impl ProjectRuntime {
    /// Trusts a project so its non-quality configuration can apply.
    ///
    /// # Errors
    /// Returns `NotFound` for an unknown project or `Unavailable` for storage errors.
    pub fn trust_project(&self, project_id: String) -> Result<(), ProjectRuntimeError> {
        self.store()?
            .trust_project(&ProjectId::new(project_id), now_ms())
            .map_err(|error| map_store_error(&error))
    }

    /// Revokes a project's configuration trust.
    ///
    /// # Errors
    /// Returns `Unavailable` when storage cannot update the flag.
    pub fn revoke_project_trust(&self, project_id: String) -> Result<(), ProjectRuntimeError> {
        self.store()?
            .revoke_project_trust(&ProjectId::new(project_id))
            .map_err(|_| ProjectRuntimeError::Unavailable)
    }

    /// Revokes a project's configuration and skill trust.
    ///
    /// # Errors
    /// Returns `Unavailable` when storage cannot update the flag.
    pub fn untrust_project(&self, project_id: String) -> Result<(), ProjectRuntimeError> {
        self.revoke_project_trust(project_id)
    }

    /// Returns whether a project is trusted.
    ///
    /// # Errors
    /// Returns `Unavailable` when storage cannot read the flag.
    pub fn is_project_trusted(&self, project_id: String) -> Result<bool, ProjectRuntimeError> {
        self.store()?
            .is_project_trusted(&ProjectId::new(project_id))
            .map_err(|_| ProjectRuntimeError::Unavailable)
    }

    /// Returns the project skill folders that await a trust decision.
    ///
    /// # Errors
    /// Returns `NotFound` for an unknown project or `Unavailable` for storage errors.
    pub fn project_skill_trust(
        &self,
        project_id: String,
    ) -> Result<ProjectSkillTrustView, ProjectRuntimeError> {
        let store = self.store()?;
        let id = ProjectId::new(project_id);
        let project = store
            .load_project(&id)
            .map_err(|_| ProjectRuntimeError::Unavailable)?
            .ok_or(ProjectRuntimeError::NotFound)?;
        let trusted = store
            .is_project_trusted(&id)
            .map_err(|_| ProjectRuntimeError::Unavailable)?;
        let root = project_dir(Path::new(&self.workspaces_root), &project);
        Ok(project_skill_trust(&root, trusted))
    }

    /// Reads project configuration issues without failing the project.
    ///
    /// # Errors
    /// Returns `NotFound` for an unknown project.
    pub fn config_issues(
        &self,
        project_id: &str,
    ) -> Result<Vec<ConfigIssueView>, ProjectRuntimeError> {
        let (_, mut issues) = self.project_config(project_id)?;
        let (_, global_issues) =
            config::load_global(&global_config_path(Path::new(&self.database_path)));
        issues.extend(global_issues);
        Ok(issues.into_iter().map(Into::into).collect())
    }

    /// Returns the effective configuration for a project.
    ///
    /// # Errors
    /// Returns `NotFound` for an unknown project.
    pub fn effective_config(
        &self,
        project_id: &str,
    ) -> Result<EffectiveConfigView, ProjectRuntimeError> {
        let (project, _) = self.project_config(project_id)?;
        let (global, _) = config::load_global(&global_config_path(Path::new(&self.database_path)));
        Ok(view(config::effective_config(
            &global,
            &project,
            &SessionConfig::default(),
        )))
    }

    /// Saves global TOML text. Malformed text is reported by `global_config_issues` in a later phase.
    ///
    /// # Errors
    /// Returns `Unavailable` when the configuration file cannot be written.
    pub fn set_global_config(&self, text: String) -> Result<(), ProjectRuntimeError> {
        let path = global_config_path(Path::new(&self.database_path));
        let folder = path.parent().ok_or(ProjectRuntimeError::Unavailable)?;
        fs::create_dir_all(folder).map_err(|_| ProjectRuntimeError::Unavailable)?;
        fs::write(path, text).map_err(|_| ProjectRuntimeError::Unavailable)
    }

    /// Reads global TOML text, if it exists.
    ///
    /// # Errors
    /// Returns `Unavailable` when the file exists but cannot be read.
    pub fn global_config(&self) -> Result<Option<String>, ProjectRuntimeError> {
        match fs::read_to_string(global_config_path(Path::new(&self.database_path))) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(ProjectRuntimeError::Unavailable),
        }
    }
}

impl ProjectRuntime {
    fn project_config(
        &self,
        project_id: &str,
    ) -> Result<(config::ProjectConfig, Vec<ConfigIssue>), ProjectRuntimeError> {
        let store = self.store()?;
        let id = ProjectId::new(project_id);
        let project = store
            .load_project(&id)
            .map_err(|_| ProjectRuntimeError::Unavailable)?
            .ok_or(ProjectRuntimeError::NotFound)?;
        let root = project_dir(Path::new(&self.workspaces_root), &project);
        let trusted = store
            .is_project_trusted(&id)
            .map_err(|_| ProjectRuntimeError::Unavailable)?;
        Ok(config::load_project(&root, trusted))
    }
}

fn view(config: EffectiveConfig) -> EffectiveConfigView {
    let model = config
        .model
        .provider
        .zip(config.model.id)
        .map(|(provider, model_id)| ModelRefView {
            provider: provider.into(),
            model_id,
        });
    EffectiveConfigView {
        executor_default: config.executor_default.into(),
        executor_origin: origin(config.executor_origin),
        allowed_commands: config.allowed_commands,
        allowed_commands_origin: origin(config.allowed_commands_origin),
        quality: config
            .quality
            .into_iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect(),
        quality_origin: origin(config.quality_origin),
        quality_origins: config
            .quality_origins
            .into_iter()
            .map(|(key, value)| format!("{key}={}", origin(value)))
            .collect(),
        model,
        model_origin: origin(config.model_origin),
    }
}

fn origin(origin: ConfigOrigin) -> String {
    match origin {
        ConfigOrigin::BuiltIn => "built_in",
        ConfigOrigin::Global => "global",
        ConfigOrigin::Project => "project",
        ConfigOrigin::Session => "session",
    }
    .into()
}

fn global_config_path(database_path: &Path) -> PathBuf {
    let folder = database_path.parent().unwrap_or_else(|| Path::new("."));
    let files = if folder.file_name().and_then(|name| name.to_str()) == Some("db") {
        folder.parent().unwrap_or(folder)
    } else {
        folder
    };
    files.join("config").join("global.toml")
}

fn map_store_error(error: &tether_store::StoreError) -> ProjectRuntimeError {
    match error {
        tether_store::StoreError::MissingProject => ProjectRuntimeError::NotFound,
        _ => ProjectRuntimeError::Unavailable,
    }
}

/// Returns the folder name of a directory entry, or `None` for non-directories.
fn skill_dir_name(entry: &fs::DirEntry) -> Option<String> {
    if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
        return None;
    }
    Some(entry.file_name().to_string_lossy().into_owned())
}

/// Returns true when the skill folder holds a `SKILL.md` that parses.
fn skill_parses(entry: &fs::DirEntry, name: &str) -> bool {
    let text = fs::read_to_string(entry.path().join("SKILL.md")).unwrap_or_default();
    tether_skills::parse_skill(name, &text).is_ok()
}

/// Adds the valid skill names found in one folder and reports whether any skill folder exists.
fn collect_skill_folder(folder: &Path, names: &mut Vec<String>) -> bool {
    let Ok(entries) = fs::read_dir(folder) else {
        return false;
    };
    let mut found = false;
    for entry in entries.flatten() {
        let Some(name) = skill_dir_name(&entry) else {
            continue;
        };
        found = true;
        if skill_parses(&entry, &name) {
            names.push(name);
        }
    }
    found
}

fn project_skill_trust(root: &Path, trusted: bool) -> ProjectSkillTrustView {
    let mut names = Vec::new();
    let mut has_project_skills = false;
    for folder in [root.join(".tether/skills"), root.join(".agents/skills")] {
        has_project_skills |= collect_skill_folder(&folder, &mut names);
    }
    names.sort();
    names.dedup();
    ProjectSkillTrustView {
        has_project_skills,
        trusted,
        skill_names: names,
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tether_store::Store;

    #[test]
    fn project_skill_trust_view_lists_skills_before_trust() {
        let temp = tempfile::tempdir().unwrap();
        let database = temp.path().join("tether.db");
        let workspaces = temp.path().join("workspaces");
        let runtime =
            ProjectRuntime::new(database.to_str().unwrap(), workspaces.to_str().unwrap()).unwrap();
        let project = runtime.create_project("Trust me".into()).unwrap();
        let store = Store::open(&database).unwrap();
        let record = store
            .load_project(&ProjectId::new(project.id.clone()))
            .unwrap()
            .unwrap();
        let skill_dir = project_dir(&workspaces, &record).join(".tether/skills/demo");
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: demo\ndescription: A demo skill.\n---\nUse it.",
        )
        .unwrap();

        let view = runtime.project_skill_trust(project.id.clone()).unwrap();
        assert_eq!(view.skill_names, vec!["demo"]);
        assert!(view.has_project_skills);
        assert!(!view.trusted);

        runtime.trust_project(project.id.clone()).unwrap();
        assert!(runtime.project_skill_trust(project.id).unwrap().trusted);
    }
}
