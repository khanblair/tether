use super::{Repo, RepoError};

impl Repo {
    /// Reads a valid HTTPS GitHub URL from the repository's `origin` remote.
    ///
    /// Invalid, credential-bearing, and non-GitHub origins return `None` so callers can use
    /// their saved project remote instead.
    ///
    /// # Errors
    /// Returns an error when the repository cannot be opened.
    pub fn github_origin_url(&self) -> Result<Option<String>, RepoError> {
        let repository = gix::open(self.path()).map_err(|_| RepoError::NotARepo)?;
        let Ok(remote) = repository.find_remote("origin") else {
            return Ok(None);
        };
        let Some(url) = remote.url(gix::remote::Direction::Fetch) else {
            return Ok(None);
        };
        let url = url.to_string();
        Ok(crate::parse_github_url(&url).is_some().then_some(url))
    }
}
