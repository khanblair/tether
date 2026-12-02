//! Persisted drawer visibility for the platform.

use std::path::Path;
use std::sync::Arc;

use tether_store::{DrawerVisibility, Store};

/// An optional drawer item can be hidden without removing its route.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each persisted drawer switch is independently optional"
)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DrawerVisibilityView {
    /// Projects.
    pub projects: bool,
    /// Needs attention.
    pub attention: bool,
    /// Usage.
    pub cost: bool,
    /// Runs.
    pub runs: bool,
    /// Artifacts.
    pub artifacts: bool,
    /// Scheduled tasks.
    pub schedules: bool,
    /// Skills shortcut.
    pub skills: bool,
    /// Session list.
    pub sessions: bool,
}

impl From<DrawerVisibility> for DrawerVisibilityView {
    fn from(value: DrawerVisibility) -> Self {
        Self {
            projects: value.projects,
            attention: value.attention,
            cost: value.cost,
            runs: value.runs,
            artifacts: value.artifacts,
            schedules: value.schedules,
            skills: value.skills,
            sessions: value.sessions,
        }
    }
}

impl From<DrawerVisibilityView> for DrawerVisibility {
    fn from(value: DrawerVisibilityView) -> Self {
        Self {
            projects: value.projects,
            attention: value.attention,
            cost: value.cost,
            runs: value.runs,
            artifacts: value.artifacts,
            schedules: value.schedules,
            skills: value.skills,
            sessions: value.sessions,
        }
    }
}

/// Reading or saving drawer preferences failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum DrawerRuntimeError {
    /// The app database or saved preference is unavailable.
    #[error("drawer preferences are unavailable")]
    Unavailable,
}

/// The shared Rust preference store for Android drawer controls.
#[derive(uniffi::Object)]
pub struct DrawerRuntime {
    database_path: String,
}

#[uniffi::export]
impl DrawerRuntime {
    /// Opens the app database.
    ///
    /// # Errors
    /// Returns an error when storage cannot open.
    #[uniffi::constructor]
    pub fn new(database_path: &str) -> Result<Arc<Self>, DrawerRuntimeError> {
        Store::open(Path::new(database_path)).map_err(|_| DrawerRuntimeError::Unavailable)?;
        Ok(Arc::new(Self {
            database_path: database_path.to_owned(),
        }))
    }

    /// Returns the saved state, with all optional items shown on first use.
    ///
    /// # Errors
    /// Returns an error when storage cannot read.
    pub fn visibility(&self) -> Result<DrawerVisibilityView, DrawerRuntimeError> {
        self.store()?
            .drawer_visibility()
            .map(Into::into)
            .map_err(|_| DrawerRuntimeError::Unavailable)
    }

    /// Saves all optional items and returns the resulting state.
    ///
    /// # Errors
    /// Returns an error when storage cannot write.
    pub fn set_visibility(
        &self,
        value: DrawerVisibilityView,
    ) -> Result<DrawerVisibilityView, DrawerRuntimeError> {
        self.store()?
            .set_drawer_visibility(value.into())
            .map_err(|_| DrawerRuntimeError::Unavailable)?;
        Ok(value)
    }

    /// Restores every optional item.
    ///
    /// # Errors
    /// Returns an error when storage cannot write.
    pub fn restore_defaults(&self) -> Result<DrawerVisibilityView, DrawerRuntimeError> {
        self.set_visibility(DrawerVisibility::all().into())
    }
}

impl DrawerRuntime {
    fn store(&self) -> Result<Store, DrawerRuntimeError> {
        Store::open(Path::new(&self.database_path)).map_err(|_| DrawerRuntimeError::Unavailable)
    }
}
