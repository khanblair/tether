//! Resolves the remote URL that a project's Git actions should use.

use std::path::Path;

use tether_store::Store;
use tether_types::ProjectId;

pub(crate) fn current_project_remote(
    store: &Store,
    project_root: &Path,
    project_id: &ProjectId,
) -> Result<Option<String>, String> {
    let saved = store
        .project_remote(project_id)
        .map_err(|_| "project remote is unavailable".to_owned())?;
    let origin = tether_vcs::Repo::open(project_root)
        .ok()
        .and_then(|repo| repo.github_origin_url().ok().flatten());
    let Some(origin) = origin else {
        return Ok(saved.and_then(|remote| remote.remote_url));
    };
    let default_branch = saved
        .as_ref()
        .and_then(|remote| remote.default_branch.as_deref())
        .unwrap_or("main");
    if saved
        .as_ref()
        .and_then(|remote| remote.remote_url.as_deref())
        != Some(origin.as_str())
    {
        store
            .set_project_remote(project_id, &origin, default_branch)
            .map_err(|_| "project remote could not be saved".to_owned())?;
    }
    Ok(Some(origin))
}
