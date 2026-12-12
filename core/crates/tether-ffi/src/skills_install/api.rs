//! Platform-facing skill install, quarantine, and upkeep entry points.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use tether_skills::{plan_upkeep, trim_archive};
use tether_store::Store;

use super::download::{RemoteDownloader, SkillDownloader};
use super::scope::valid_name;
use super::views::{
    InstalledSkillView, QuarantineView, ScanVerdictView, SkillScopeView, SkillUpkeepView,
};
use super::zip_url::parse_skill_install_url;
use crate::skills::{SkillsRuntime, SkillsRuntimeError};

#[uniffi::export]
impl SkillsRuntime {
    /// Previews a remote skill in quarantine without installing it.
    ///
    /// # Errors
    /// Returns a typed URL, download, archive, scan, or storage error.
    pub fn skill_install_preview_url(
        &self,
        url: String,
    ) -> Result<QuarantineView, SkillsRuntimeError> {
        self.skill_install_preview_url_with(url, Arc::new(RemoteDownloader))
    }

    /// Previews pasted skill text in quarantine without installing it.
    ///
    /// # Errors
    /// Returns a typed validation, scan, or storage error.
    #[expect(clippy::needless_pass_by_value, reason = "UniFFI passes owned values")]
    pub fn skill_install_preview_text(
        &self,
        text: String,
    ) -> Result<QuarantineView, SkillsRuntimeError> {
        if text.is_empty() {
            return Err(SkillsRuntimeError::InvalidSkill);
        }
        if text.len() > 100 * 1024 {
            return Err(SkillsRuntimeError::TooLarge);
        }
        let name = super::preview::declared_name(&text).ok_or(SkillsRuntimeError::InvalidSkill)?;
        if !valid_name(&name) {
            return Err(SkillsRuntimeError::InvalidSkill);
        }
        self.preview_text(&name, &text, "Pasted text".into())
    }

    /// Previews a local ZIP skill in quarantine without installing it.
    ///
    /// # Errors
    /// Returns a typed archive, scan, or storage error.
    #[expect(clippy::needless_pass_by_value, reason = "UniFFI passes owned values")]
    pub fn skill_install_preview_zip(
        &self,
        zip_path: String,
    ) -> Result<QuarantineView, SkillsRuntimeError> {
        let path = PathBuf::from(&zip_path);
        if fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
            return Err(SkillsRuntimeError::InvalidPath);
        }
        if fs::metadata(&path).is_ok_and(|metadata| metadata.len() > super::BODY_CAP as u64) {
            return Err(SkillsRuntimeError::TooLarge);
        }
        let bytes = fs::read(path).map_err(|_| SkillsRuntimeError::Download)?;
        if bytes.len() > super::BODY_CAP {
            return Err(SkillsRuntimeError::TooLarge);
        }
        self.preview_bytes(&bytes, "Local ZIP".into())
    }

    /// Approves one clean quarantined skill and moves it without changing its files.
    ///
    /// # Errors
    /// Returns a typed quarantine, trust, collision, or storage error.
    #[expect(clippy::needless_pass_by_value, reason = "UniFFI passes owned values")]
    pub fn approve_skill_install(
        &self,
        id: String,
        scope: SkillScopeView,
    ) -> Result<InstalledSkillView, SkillsRuntimeError> {
        let record = self.record(&id)?;
        if record.scan.verdict == ScanVerdictView::Blocked {
            return Err(SkillsRuntimeError::Blocked);
        }
        let target_root = self.scope_root(&scope)?;
        let target = target_root.join(&record.name);
        if fs::symlink_metadata(&target).is_ok() {
            return Err(SkillsRuntimeError::AlreadyInstalled);
        }
        fs::create_dir_all(&target_root).map_err(|_| SkillsRuntimeError::Unavailable)?;
        fs::rename(&record.skill_dir, &target).map_err(|_| SkillsRuntimeError::Unavailable)?;
        drop(fs::remove_dir_all(&record.id_dir));
        drop(tether_skills::SkillsCatalog::discover(
            tether_skills::DiscoverInput {
                project_root: None,
                project_trusted: false,
                user_dir: &target_root,
                bundled: &[],
            },
        ));
        Ok(InstalledSkillView {
            name: record.name,
            scope,
        })
    }

    /// Removes one quarantined skill.
    ///
    /// # Errors
    /// Returns an invalid id or storage error.
    #[expect(clippy::needless_pass_by_value, reason = "UniFFI passes owned values")]
    pub fn discard_quarantine(&self, id: String) -> Result<(), SkillsRuntimeError> {
        let path = self.quarantine_dir(&id)?;
        fs::remove_dir_all(path).map_err(|_| SkillsRuntimeError::Unavailable)
    }

    /// Cancels one preview and removes every quarantined byte.
    ///
    /// # Errors
    /// Returns an invalid id or storage error.
    pub fn cancel_skill_install(&self, id: String) -> Result<(), SkillsRuntimeError> {
        self.discard_quarantine(id)
    }

    /// Runs file-backed stale and archive transitions for user skills.
    ///
    /// # Errors
    /// Returns a storage error when a state transition cannot be applied.
    pub fn run_skill_upkeep(&self, now_ms: i64) -> Result<SkillUpkeepView, SkillsRuntimeError> {
        self.expire_quarantine(now_ms)?;
        let usages = self.usages()?;
        let actions = plan_upkeep(&usages, now_ms)
            .into_iter()
            .map(|action| self.apply_action(action))
            .collect::<Result<Vec<_>, _>>()?;
        let archived_count = actions
            .iter()
            .filter(|action| matches!(action.to, super::views::SkillStateView::Archived))
            .count();
        let max_age_days = self
            .database_path
            .as_deref()
            .map(Store::open)
            .transpose()
            .map_err(|_| SkillsRuntimeError::Unavailable)?
            .map(|store| store.skills_archive_max_age_days())
            .transpose()
            .map_err(|_| SkillsRuntimeError::Unavailable)?
            .unwrap_or(90);
        let removed_count = trim_archive(&self.root, max_age_days, now_ms)
            .map_err(|_| SkillsRuntimeError::Unavailable)?;
        Ok(SkillUpkeepView {
            actions,
            archived_count: u32::try_from(archived_count).unwrap_or(u32::MAX),
            archive_path: self.root.join(".archive").display().to_string(),
            removed_count: u32::try_from(removed_count).unwrap_or(u32::MAX),
        })
    }

    /// Reads the age limit for archived skills. Zero keeps archives forever.
    ///
    /// # Errors
    /// Returns an unavailable error when this runtime has no database.
    pub fn skill_archive_max_age_days(&self) -> Result<u32, SkillsRuntimeError> {
        self.database_path
            .as_deref()
            .ok_or(SkillsRuntimeError::Unavailable)
            .and_then(|path| {
                Store::open(path)
                    .map_err(|_| SkillsRuntimeError::Unavailable)?
                    .skills_archive_max_age_days()
                    .map_err(|_| SkillsRuntimeError::Unavailable)
            })
    }

    /// Saves the age limit for archived skills. Zero keeps archives forever.
    ///
    /// # Errors
    /// Returns an unavailable error when this runtime has no database.
    pub fn set_skill_archive_max_age_days(&self, days: u32) -> Result<(), SkillsRuntimeError> {
        self.database_path
            .as_deref()
            .ok_or(SkillsRuntimeError::Unavailable)
            .and_then(|path| {
                Store::open(path)
                    .map_err(|_| SkillsRuntimeError::Unavailable)?
                    .set_skills_archive_max_age_days(days)
                    .map_err(|_| SkillsRuntimeError::Unavailable)
            })
    }

    /// Restores an archived user skill.
    ///
    /// # Errors
    /// Returns a missing, collision, invalid-name, or storage error.
    #[expect(clippy::needless_pass_by_value, reason = "UniFFI passes owned values")]
    pub fn restore_skill(&self, name: String) -> Result<(), SkillsRuntimeError> {
        if !valid_name(&name) {
            return Err(SkillsRuntimeError::InvalidPath);
        }
        let source = self.root.join(".archive").join(&name);
        let target = self.root.join(&name);
        if fs::symlink_metadata(&source).is_err() {
            return Err(SkillsRuntimeError::NotFound);
        }
        if fs::symlink_metadata(&target).is_ok() {
            return Err(SkillsRuntimeError::AlreadyInstalled);
        }
        fs::rename(source, target).map_err(|_| SkillsRuntimeError::Unavailable)
    }
}

impl SkillsRuntime {
    /// Previews a validated remote skill with an injected downloader.
    pub(crate) fn skill_install_preview_url_with(
        &self,
        url: String,
        downloader: Arc<dyn SkillDownloader>,
    ) -> Result<QuarantineView, SkillsRuntimeError> {
        let source = parse_skill_install_url(&url)?;
        let label = source.source_label(&url);
        self.preview_with(url, downloader, label)
    }
}
