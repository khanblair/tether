//! Record types returned by backup creation, inspection, and restore calls.

/// Options for creating or restoring a backup.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BackupOptionsView {
    pub project_ids: Option<Vec<String>>,
    pub include_history: bool,
    pub passphrase: Option<String>,
}

/// A project listed in a backup preview.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BackupProjectView {
    pub project_id: String,
    pub name: String,
    pub bytes: u64,
}

/// The result of creating a backup.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BackupSummaryView {
    pub bytes: u64,
    pub files: u64,
    pub encrypted: bool,
    pub project_count: u64,
    pub session_count: u64,
    pub message_count: u64,
}

/// A verified backup and the credentials it cannot carry between phones.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BackupPreviewView {
    pub created_at_ms: i64,
    pub app_version: String,
    pub schema_version: u32,
    pub projects: Vec<BackupProjectView>,
    pub session_count: u64,
    pub message_count: u64,
    pub encrypted: bool,
    pub missing_keys: Vec<String>,
}

/// The verified changes that a staged restore will apply.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RestorePlanView {
    pub projects: Vec<BackupProjectView>,
    pub session_count: u64,
    pub message_count: u64,
    pub encrypted: bool,
    pub missing_keys: Vec<String>,
}

/// The result of applying a staged restore.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct RestoreOutcomeView {
    pub applied: bool,
    pub recovered: bool,
    pub project_count: u64,
}
