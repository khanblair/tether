//! Project workspace: path guard, file index, search, and archives.

pub mod archive;
mod file_index;
mod ignore_rules;
mod path_guard;
mod workspace_edit;

pub use file_index::{FileIndex, IndexedFile, SearchHit};
pub use path_guard::PathGuard;
pub use workspace_edit::{Hunk, HunkLine, RevertError, RevertOutcome, revert_hunk};

#[cfg(test)]
mod file_index_tests;
#[cfg(test)]
mod ignore_rules_tests;
#[cfg(test)]
mod path_guard_tests;
#[cfg(test)]
mod workspace_edit_tests;
