use super::diff::tree_entry;
use super::helpers::validate_relative;
use super::{Repo, RepoError};

impl Repo {
    /// Reads the staged blob at a repository-relative path, if it exists.
    ///
    /// # Errors
    /// Returns an error for an invalid path or an unreadable index or blob.
    pub fn read_index_blob(&self, path: &str) -> Result<Option<Vec<u8>>, RepoError> {
        validate_relative(path)?;
        let repo = self.git()?;
        let index = repo.open_index().map_err(|_| RepoError::Git)?;
        let id = index
            .entries_with_paths_by_filter_map(|entry_path, entry| {
                (entry_path == path && entry.stage() == gix::index::entry::Stage::Unconflicted)
                    .then_some(entry.id)
            })
            .next()
            .map(|(_, id)| id);
        id.map(|id| {
            repo.find_blob(id)
                .map(|blob| blob.data.clone())
                .map_err(|_| RepoError::Git)
        })
        .transpose()
    }

    /// Reads the blob at `HEAD` for a repository-relative path, if it exists.
    ///
    /// # Errors
    /// Returns an error for an invalid path or an unreadable tree or blob.
    pub fn read_head_blob(&self, path: &str) -> Result<Option<Vec<u8>>, RepoError> {
        validate_relative(path)?;
        let repo = self.git()?;
        let tree = repo.head_tree_id_or_empty().map_err(|_| RepoError::Git)?;
        let id = tree_entry(&repo, tree.detach(), path).map(|entry| entry.id);
        id.map(|id| {
            repo.find_blob(id)
                .map(|blob| blob.data.clone())
                .map_err(|_| RepoError::Git)
        })
        .transpose()
    }
}
