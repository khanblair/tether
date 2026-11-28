//! Additional views for vault diagnostics.

/// Counts the files handled by a vault import.
#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct VaultImportReportView {
    /// Number of new files written.
    pub imported: u64,
    /// Number of identical or unsupported files skipped.
    pub skipped: u64,
    /// Number of changed files saved beside an existing file.
    pub conflicts: u64,
    /// Markdown files rejected because their content is unsafe.
    pub rejected: Vec<String>,
}

/// Changes made by a shared-folder sync.
#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct VaultSyncReportView {
    /// Paths copied into the private vault.
    pub copied_to_private: Vec<String>,
    /// Paths copied into the shared folder.
    pub copied_to_shared: Vec<String>,
    /// Original paths with two different edits.
    pub conflicts: Vec<String>,
    /// Markdown files rejected because their content is unsafe.
    pub rejected: Vec<String>,
}

/// A complete vault lint result.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VaultLintView {
    /// Notes with no incoming links.
    pub orphans: Vec<String>,
    /// Links whose target note does not exist.
    pub unresolved: Vec<VaultUnresolvedLinkView>,
    /// Notes skipped while rebuilding the index.
    pub invalid: Vec<VaultInvalidNoteView>,
}

/// A wikilink whose target note does not exist.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VaultUnresolvedLinkView {
    /// Relative path of the note containing the link.
    pub from: String,
    /// Target text as written in the link.
    pub target: String,
}

/// A note that could not be included in the rebuilt index.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VaultInvalidNoteView {
    /// Relative path of the invalid note.
    pub path: String,
    /// Short reason the note was skipped.
    pub reason: String,
}
