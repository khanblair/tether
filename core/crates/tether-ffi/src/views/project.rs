//! A project's public fields for the platform.

use tether_store::ProjectRecord;

use crate::{PermissionModeView, ProviderView};

/// Project details and session activity.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ProjectView {
    /// Project id.
    pub id: String,
    /// Trimmed display name.
    pub name: String,
    /// Directory name relative to the project's root.
    pub path: String,
    /// Absolute project root, or `None` for the private default root.
    pub root: Option<String>,
    /// Creation time in Unix milliseconds.
    pub created_at_ms: i64,
    /// Newest session activity, or creation time when empty.
    pub last_activity_ms: i64,
    /// Number of sessions.
    pub session_count: u32,
    /// Default provider for new sessions, when a model is saved.
    pub default_provider: Option<ProviderView>,
    /// Default model id for new sessions, when a model is saved.
    pub default_model_id: Option<String>,
    /// Default permission mode for new sessions.
    pub default_mode: Option<PermissionModeView>,
    /// Whether the project is pinned.
    pub pinned: bool,
}

impl From<ProjectRecord> for ProjectView {
    fn from(project: ProjectRecord) -> Self {
        Self {
            id: project.id.into(),
            name: project.name,
            path: project.path,
            root: project.root,
            created_at_ms: project.created_at,
            last_activity_ms: project.last_activity_at,
            session_count: project.session_count,
            default_provider: project.default_provider.map(Into::into),
            default_model_id: project.default_model_id,
            default_mode: project.default_mode.map(Into::into),
            pinned: project.pinned,
        }
    }
}

/// The private default and saved roots used by project creation.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct WorkspaceLocationView {
    /// The app's private default root.
    pub default_root: String,
    /// The root saved for new projects, if any.
    pub new_project_root: Option<String>,
    /// The root where the next project will be created.
    pub effective_root: String,
}
