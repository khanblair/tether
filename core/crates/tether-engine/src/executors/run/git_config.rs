//! Checks the small Git config surface allowed during a token-bearing run.
//!
//! Only ordinary repository metadata, GitHub HTTPS remotes, branch tracking, and
//! harmless identity and pull settings are allowed. The check runs on the host
//! because repository config and global config could otherwise select code that
//! inherits the GitHub token.
//!
//! The check also decides which Git directory the guest process uses. When the
//! host finds a `.git` folder, the run pins Git to it. When there is none, the
//! run may only be a `clone` or `ls-remote`, and Git must not search above the
//! workspace. Git's own discovery would otherwise pick up a bare-looking folder
//! that the model made, and its config would never be checked.

use std::fs;
use std::path::{Component, Path, PathBuf};

use super::git_auth::{command_remote, git_subcommand};
use super::git_config_parse::{ParsedConfig, parse_config};

const MAX_CONFIG_BYTES: u64 = 64 * 1024;
const CONFIG_ADVICE: &str = "Remove it from .git/config, or run the command without git_auth.";
const NO_REPOSITORY: &str =
    "no .git directory was found from the working directory to the workspace root";
const BARE_REFUSAL: &str = "git_auth refused a folder that looks like a bare Git repository (it has HEAD, objects and refs). Remove those entries, or run the command without git_auth.";
const PATH_REFUSAL: &str = "git_auth cannot pin a repository whose path has characters other than letters, digits, dot, underscore, slash and dash.";

/// The guest directory that Git must not search above. It is the parent of `/workspace`.
///
/// Git treats each listed directory as one it must not enter. Listing `/`
/// stops the search before it checks anything above the workspace.
pub(super) const NO_REPOSITORY_CEILING: &str = "/";
pub(super) const GIT_AUTH_BACKGROUND_REFUSAL: &str =
    "git_auth refused while a background process is running. Stop the background process first.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GitConfigInfo {
    pub(super) remotes: Vec<String>,
    pub(super) repository: GuestRepository,
}

/// How the guest process finds its repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum GuestRepository {
    /// The host found a `.git` folder. Git uses exactly this folder.
    Pinned { git_dir: String, work_tree: String },
    /// No repository exists yet, so `clone` or `ls-remote` runs without one.
    NoRepository,
    /// A `clone` runs inside a repository. It creates its own repository, so it cannot
    /// run with `GIT_DIR` set; Git finds the repository that the host already checked.
    Discovered,
}

pub(super) fn check(workspace: &Path, cwd: &str, command: &str) -> Result<GitConfigInfo, String> {
    check_with_background(workspace, cwd, command, false)
}

pub(super) fn check_with_background(
    workspace: &Path,
    cwd: &str,
    command: &str,
    background_running: bool,
) -> Result<GitConfigInfo, String> {
    if background_running {
        return Err(GIT_AUTH_BACKGROUND_REFUSAL.into());
    }
    let start = workspace.join(cwd);
    if !start.starts_with(workspace) {
        return Err("the working directory is outside the workspace".into());
    }
    let chain = directories_up(workspace, &start);
    let Some(git_dir) = find_git_dir(&chain)? else {
        return check_without_repository(&chain, command);
    };
    refuse_common_directory(&git_dir)?;
    let parsed = read_config(&git_dir)?;
    validate_parsed(&parsed)?;
    let remotes = remotes_for_command(&parsed, command)?;
    if git_subcommand(command)? == "clone" {
        return clone_inside_repository(&chain, &git_dir, remotes);
    }
    let work_tree = git_dir.parent().unwrap_or(workspace);
    Ok(GitConfigInfo {
        remotes,
        repository: GuestRepository::Pinned {
            git_dir: guest_path(workspace, &git_dir)?,
            work_tree: guest_path(workspace, work_tree)?,
        },
    })
}

fn refuse_common_directory(git_dir: &Path) -> Result<(), String> {
    match fs::symlink_metadata(git_dir.join("commondir")) {
        Ok(_) => Err(rejected("git common directory")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("could not inspect .git/commondir: {error}")),
    }
}

/// A `clone` creates its own repository, so the run cannot pin `GIT_DIR`. Git then finds
/// the repository by its own search, which checks each folder from the working directory
/// upward and takes a bare-looking folder before a `.git` higher up. So no folder from the
/// working directory up to the repository root may look bare.
fn clone_inside_repository(
    chain: &[PathBuf],
    git_dir: &Path,
    remotes: Vec<String>,
) -> Result<GitConfigInfo, String> {
    let repository_root = git_dir.parent();
    for directory in chain {
        if looks_like_bare_repository(directory) {
            return Err(BARE_REFUSAL.into());
        }
        if Some(directory.as_path()) == repository_root {
            break;
        }
    }
    Ok(GitConfigInfo {
        remotes,
        repository: GuestRepository::Discovered,
    })
}

/// Lists the working directory and each parent up to and including the workspace root.
fn directories_up(workspace: &Path, start: &Path) -> Vec<PathBuf> {
    let mut directories = Vec::new();
    let mut current = start.to_path_buf();
    loop {
        directories.push(current.clone());
        if current == workspace || !current.pop() {
            return directories;
        }
    }
}

/// Returns the first `.git` folder in the chain, or `None` when there is none.
fn find_git_dir(chain: &[PathBuf]) -> Result<Option<PathBuf>, String> {
    for directory in chain {
        let candidate = directory.join(".git");
        match fs::symlink_metadata(&candidate) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(".git must be a real directory".into());
            }
            Ok(_) => return Ok(Some(candidate)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("could not inspect .git: {error}")),
        }
    }
    Ok(None)
}

/// Allows `clone` and `ls-remote` without a repository, after checking that Git
/// cannot find one above the workspace.
fn check_without_repository(chain: &[PathBuf], command: &str) -> Result<GitConfigInfo, String> {
    if chain
        .iter()
        .any(|directory| looks_like_bare_repository(directory))
    {
        return Err(BARE_REFUSAL.into());
    }
    let subcommand = git_subcommand(command)?;
    if !matches!(subcommand.as_str(), "clone" | "ls-remote") {
        return Err(NO_REPOSITORY.into());
    }
    let remotes = remotes_for_command(&ParsedConfig::default(), command)?;
    Ok(GitConfigInfo {
        remotes,
        repository: GuestRepository::NoRepository,
    })
}

/// Mirrors Git's test for a bare repository: a `HEAD` file plus `objects` and
/// `refs` folders. Symlinks do not count, so a link cannot make the test pass.
fn looks_like_bare_repository(directory: &Path) -> bool {
    is_regular_file(&directory.join("HEAD"))
        && is_real_directory(&directory.join("objects"))
        && is_real_directory(&directory.join("refs"))
}

fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

fn is_real_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

fn read_config(git_dir: &Path) -> Result<ParsedConfig, String> {
    let config_path = git_dir.join("config");
    let metadata = fs::symlink_metadata(&config_path)
        .map_err(|error| format!("could not read .git/config: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(".git/config must be a regular file".into());
    }
    if metadata.len() > MAX_CONFIG_BYTES {
        return Err(".git/config is larger than 64 KiB".into());
    }
    let text = fs::read_to_string(&config_path)
        .map_err(|error| format!(".git/config is not valid UTF-8: {error}"))?;
    parse_config(&text)
}

/// Checks each remote URL and each `branch.<name>.remote` value. Git uses the
/// branch value for `pull` and `push` without arguments, so it must name a
/// remote that the config defines, or the local repository (`.`).
fn validate_parsed(parsed: &ParsedConfig) -> Result<(), String> {
    for remote in &parsed.remotes {
        validate_url(&remote.url)
            .map_err(|reason| rejected(&format!("remote.{}.url ({reason})", remote.name)))?;
    }
    for (branch, remote) in &parsed.branch_remotes {
        if remote != "." && !parsed.remote_sections.contains(remote) {
            return Err(rejected(&format!("branch.{branch}.remote")));
        }
    }
    Ok(())
}

/// Turns a host path inside the workspace into the matching guest path.
fn guest_path(workspace: &Path, host: &Path) -> Result<String, String> {
    let relative = host
        .strip_prefix(workspace)
        .map_err(|_| "the repository is outside the workspace".to_owned())?;
    let mut guest = String::from("/workspace");
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(PATH_REFUSAL.into());
        };
        let name = name.to_str().ok_or_else(|| PATH_REFUSAL.to_owned())?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        {
            return Err(PATH_REFUSAL.into());
        }
        guest.push('/');
        guest.push_str(name);
    }
    Ok(guest)
}

fn validate_url(url: &str) -> Result<(), &'static str> {
    if !url.starts_with("https://github.com/") {
        return Err("remote must start with https://github.com/");
    }
    if url.contains('@')
        || url.contains('\\')
        || url
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return Err("remote contains a forbidden character");
    }
    let path = &url["https://github.com/".len()..];
    let Some((owner, repository)) = path.split_once('/') else {
        return Err("remote must include an owner and repository path");
    };
    if owner.is_empty() || repository.is_empty() {
        return Err("remote must include an owner and repository path");
    }
    Ok(())
}

fn remotes_for_command(config: &ParsedConfig, command: &str) -> Result<Vec<String>, String> {
    let named = command_remote(command).map_err(|error| rejected(&error))?;
    if let Some(remote) = named {
        if remote.starts_with("https://") {
            validate_url(&remote).map_err(|reason| rejected(&format!("remote URL ({reason})")))?;
            return Ok(vec![remote]);
        }
        let urls = urls_named(config, &remote);
        if urls.is_empty() {
            return Err(rejected(&format!("remote.{remote}")));
        }
        return Ok(urls);
    }
    let origin = urls_named(config, "origin");
    if !origin.is_empty() {
        return Ok(origin);
    }
    for (_, branch_remote) in &config.branch_remotes {
        let urls = urls_named(config, branch_remote);
        if !urls.is_empty() {
            return Ok(urls);
        }
    }
    Ok(config.remotes.iter().map(|item| item.url.clone()).collect())
}

fn urls_named(config: &ParsedConfig, name: &str) -> Vec<String> {
    config
        .remotes
        .iter()
        .filter(|item| item.name == name)
        .map(|item| item.url.clone())
        .collect()
}

pub(super) fn rejected(key: &str) -> String {
    format!("git_auth refused {key}. {CONFIG_ADVICE}")
}
