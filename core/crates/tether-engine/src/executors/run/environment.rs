use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use tether_secrets::Secret;
use tether_vcs::Identity;

use super::git_config::{GuestRepository, NO_REPOSITORY_CEILING};

/// Reads the saved Git identity when a Linux command starts.
pub type GitIdentityProvider = Arc<dyn Fn() -> Option<Identity> + Send + Sync>;

impl super::RunTools {
    /// Adds the live provider for the saved Git identity.
    #[must_use]
    pub fn with_git_identity(mut self, provider: GitIdentityProvider) -> Self {
        self.git_identity = provider;
        self
    }
}

const MAX_IDENTITY_CHARS: usize = 200;
pub(super) const TOKEN_FILE_ENV: &str = "TETHER_GIT_TOKEN_FILE";
const AUTH_SCRATCH_DIR: &str = "run-scratch";
const AUTH_SCRATCH_PREFIX: &str = "auth-";
static SWEPT_SCRATCH_ROOTS: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();

/// Owns one temporary GitHub token file and removes it when the run ends.
pub(super) struct AuthScratch {
    directory: tempfile::TempDir,
    token_path: PathBuf,
}

impl AuthScratch {
    pub(super) fn create(packs_root: &Path, token: &Secret) -> Result<Self, String> {
        let scratch_root = scratch_root(packs_root);
        fs::create_dir_all(&scratch_root).map_err(|_| "auth scratch is unavailable".to_owned())?;
        set_mode(&scratch_root, 0o700)?;
        let directory = tempfile::Builder::new()
            .prefix(AUTH_SCRATCH_PREFIX)
            .tempdir_in(&scratch_root)
            .map_err(|_| "auth scratch is unavailable".to_owned())?;
        set_mode(directory.path(), 0o700)?;
        let token_path = directory.path().join("token");
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options
            .open(&token_path)
            .map_err(|_| "auth scratch is unavailable".to_owned())?;
        set_mode(&token_path, 0o600)?;
        let text = token
            .expose_text()
            .map_err(|_| "GitHub login is unavailable".to_owned())?;
        file.write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|_| "auth scratch is unavailable".to_owned())?;
        Ok(Self {
            directory,
            token_path,
        })
    }

    pub(super) fn token_path(&self) -> &Path {
        &self.token_path
    }

    pub(super) fn cleanup(self) {
        drop(fs::remove_file(&self.token_path));
        drop(self.directory.close());
    }
}

/// Sweeps stale auth folders only on the first use of each scratch root.
pub(super) fn sweep_auth_scratch_once(packs_root: &Path) -> Result<(), String> {
    let roots = SWEPT_SCRATCH_ROOTS.get_or_init(|| Mutex::new(HashSet::new()));
    let mut swept = roots
        .lock()
        .map_err(|_| "auth scratch is unavailable".to_owned())?;
    let root = scratch_root(packs_root);
    if swept.contains(&root) {
        return Ok(());
    }
    sweep_auth_scratch(packs_root)?;
    swept.insert(root);
    Ok(())
}

pub(super) fn sweep_auth_scratch(packs_root: &Path) -> Result<(), String> {
    let root = scratch_root(packs_root);
    fs::create_dir_all(&root).map_err(|_| "auth scratch is unavailable".to_owned())?;
    set_mode(&root, 0o700)?;
    let entries = fs::read_dir(&root).map_err(|_| "auth scratch is unavailable".to_owned())?;
    for entry in entries {
        let Ok(entry) = entry else { continue };
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with(AUTH_SCRATCH_PREFIX)
            && entry.file_type().is_ok_and(|kind| kind.is_dir())
        {
            drop(fs::remove_file(entry.path().join("token")));
            drop(fs::remove_dir_all(entry.path()));
        }
    }
    Ok(())
}

fn scratch_root(packs_root: &Path) -> PathBuf {
    packs_root
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .join(AUTH_SCRATCH_DIR)
}

fn set_mode(path: &Path, mode: u32) -> Result<(), String> {
    #[cfg(unix)]
    std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(mode))
        .map_err(|_| "auth scratch is unavailable".to_owned())?;
    #[cfg(not(unix))]
    let _ = (path, mode);
    Ok(())
}

pub(super) fn extra_env(
    provider: &GitIdentityProvider,
    token_file: Option<&Path>,
) -> Vec<(String, String)> {
    let mut environment = vec![
        ("GIT_TERMINAL_PROMPT".into(), "0".into()),
        ("GIT_CONFIG_COUNT".into(), "1".into()),
        ("GIT_CONFIG_KEY_0".into(), "safe.directory".into()),
        ("GIT_CONFIG_VALUE_0".into(), "/workspace".into()),
    ];
    if let Some(identity) = provider().filter(valid_identity) {
        environment.extend([
            ("GIT_AUTHOR_NAME".into(), identity.name.clone()),
            ("GIT_AUTHOR_EMAIL".into(), identity.email.clone()),
            ("GIT_COMMITTER_NAME".into(), identity.name),
            ("GIT_COMMITTER_EMAIL".into(), identity.email),
        ]);
    }
    if let Some(token_file) = token_file {
        let config = [
            ("core.hooksPath", "/dev/null"),
            ("credential.helper", ""),
            ("http.sslVerify", "true"),
            ("http.proxy", ""),
            ("https.proxy", ""),
            ("core.fsmonitor", ""),
        ];
        environment.extend([
            ("GIT_ALLOW_PROTOCOL".into(), "https".into()),
            ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
            ("GIT_CONFIG_GLOBAL".into(), "/dev/null".into()),
            ("GIT_ASKPASS".into(), "/usr/local/bin/tether-askpass".into()),
            (
                TOKEN_FILE_ENV.into(),
                token_file.to_string_lossy().into_owned(),
            ),
        ]);
        environment[1].1 = (1 + config.len()).to_string();
        for (index, (key, value)) in config.into_iter().enumerate() {
            let index = index + 1;
            environment.extend([
                (format!("GIT_CONFIG_KEY_{index}"), key.into()),
                (format!("GIT_CONFIG_VALUE_{index}"), value.into()),
            ]);
        }
    }
    environment
}

/// Tells Git which repository to use, so a folder the model made cannot replace it.
///
/// The host has already checked the config of the repository it pins to. A
/// `clone` or `ls-remote` without a repository gets a ceiling instead, so Git
/// does not search above the workspace.
pub(super) fn repository_env(repository: &GuestRepository) -> Vec<(String, String)> {
    match repository {
        GuestRepository::Pinned { git_dir, work_tree } => vec![
            ("GIT_DIR".into(), git_dir.clone()),
            ("GIT_COMMON_DIR".into(), git_dir.clone()),
            ("GIT_WORK_TREE".into(), work_tree.clone()),
        ],
        GuestRepository::NoRepository | GuestRepository::Discovered => vec![(
            "GIT_CEILING_DIRECTORIES".into(),
            NO_REPOSITORY_CEILING.into(),
        )],
    }
}

fn valid_identity(identity: &Identity) -> bool {
    valid_identity_value(&identity.name) && valid_identity_value(&identity.email)
}

fn valid_identity_value(value: &str) -> bool {
    value.chars().count() <= MAX_IDENTITY_CHARS
        && !value
            .chars()
            .any(|character| character == '\0' || character == '\n' || character == '\r')
}

#[cfg(test)]
mod tests {
    use super::super::git_config::GuestRepository;
    use super::{
        GitIdentityProvider, TOKEN_FILE_ENV, extra_env, repository_env, sweep_auth_scratch,
    };
    use std::path::Path;
    use tether_vcs::Identity;

    fn env_value<'a>(environment: &'a [(String, String)], name: &str) -> Option<&'a str> {
        environment
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    #[test]
    fn pinned_repository_sets_git_dir_and_work_tree() {
        let environment = repository_env(&GuestRepository::Pinned {
            git_dir: "/workspace/.git".into(),
            work_tree: "/workspace".into(),
        });

        assert_eq!(
            environment,
            [
                ("GIT_DIR".to_owned(), "/workspace/.git".to_owned()),
                ("GIT_COMMON_DIR".to_owned(), "/workspace/.git".to_owned()),
                ("GIT_WORK_TREE".to_owned(), "/workspace".to_owned()),
            ]
        );
    }

    #[test]
    fn missing_repository_sets_only_the_ceiling() {
        let environment = repository_env(&GuestRepository::NoRepository);

        assert_eq!(
            environment,
            [("GIT_CEILING_DIRECTORIES".to_owned(), "/".to_owned())]
        );
    }

    #[test]
    fn a_discovered_repository_gets_only_the_ceiling() {
        let environment = repository_env(&GuestRepository::Discovered);

        assert_eq!(env_value(&environment, "GIT_DIR"), None);
        assert_eq!(env_value(&environment, "GIT_WORK_TREE"), None);
        assert_eq!(
            env_value(&environment, "GIT_CEILING_DIRECTORIES"),
            Some("/")
        );
    }

    #[test]
    fn always_sets_prompt_and_safe_directory_values() {
        let provider: GitIdentityProvider = std::sync::Arc::new(|| None);

        let environment = extra_env(&provider, None);

        assert_eq!(env_value(&environment, "GIT_TERMINAL_PROMPT"), Some("0"));
        assert_eq!(env_value(&environment, "GIT_CONFIG_COUNT"), Some("1"));
        assert_eq!(
            env_value(&environment, "GIT_CONFIG_KEY_0"),
            Some("safe.directory")
        );
        assert_eq!(
            env_value(&environment, "GIT_CONFIG_VALUE_0"),
            Some("/workspace")
        );
    }

    #[test]
    fn adds_both_author_and_committer_values_for_a_valid_identity() {
        let provider: GitIdentityProvider = std::sync::Arc::new(|| {
            Some(Identity {
                name: "Blair Khan".into(),
                email: "blair@example.test".into(),
            })
        });

        let environment = extra_env(&provider, None);

        assert_eq!(
            env_value(&environment, "GIT_AUTHOR_NAME"),
            Some("Blair Khan")
        );
        assert_eq!(
            env_value(&environment, "GIT_AUTHOR_EMAIL"),
            Some("blair@example.test")
        );
        assert_eq!(
            env_value(&environment, "GIT_COMMITTER_NAME"),
            Some("Blair Khan")
        );
        assert_eq!(
            env_value(&environment, "GIT_COMMITTER_EMAIL"),
            Some("blair@example.test")
        );
    }

    #[test]
    fn skips_an_identity_with_control_characters_or_long_values() {
        for identity in [
            Identity {
                name: "bad\nname".into(),
                email: "blair@example.test".into(),
            },
            Identity {
                name: "B".repeat(300),
                email: "blair@example.test".into(),
            },
        ] {
            let provider: GitIdentityProvider = std::sync::Arc::new(move || Some(identity.clone()));

            let environment = extra_env(&provider, None);

            assert!(env_value(&environment, "GIT_AUTHOR_NAME").is_none());
            assert!(env_value(&environment, "GIT_AUTHOR_EMAIL").is_none());
        }
    }

    #[test]
    fn auth_environment_contains_only_the_git_process_credentials() {
        let provider: GitIdentityProvider = std::sync::Arc::new(|| None);
        let environment = extra_env(
            &provider,
            Some(Path::new("/private/run-scratch/auth-a/token")),
        );
        assert_eq!(
            env_value(&environment, "GIT_ASKPASS"),
            Some("/usr/local/bin/tether-askpass")
        );
        assert_eq!(
            env_value(&environment, TOKEN_FILE_ENV),
            Some("/private/run-scratch/auth-a/token")
        );
        assert!(
            environment
                .iter()
                .all(|(_, value)| value != "github-token-12345")
        );
        assert_eq!(env_value(&environment, "GIT_CONFIG_COUNT"), Some("7"));
        assert_eq!(
            env_value(&environment, "GIT_CONFIG_KEY_1"),
            Some("core.hooksPath")
        );
        assert_eq!(
            env_value(&environment, "GIT_CONFIG_VALUE_1"),
            Some("/dev/null")
        );
        assert_eq!(
            env_value(&environment, "GIT_CONFIG_KEY_6"),
            Some("core.fsmonitor")
        );
        assert!(env_value(&environment, "GIT_CONFIG_VALUE_6").is_some_and(str::is_empty));

        let normal = extra_env(&provider, None);
        assert!(env_value(&normal, "GIT_ASKPASS").is_none());
        assert!(env_value(&normal, TOKEN_FILE_ENV).is_none());
    }

    #[test]
    fn auth_scratch_sweep_removes_only_stale_auth_directories() {
        let root = tempfile::tempdir().unwrap();
        let scratch = root.path().join("run-scratch");
        let stale = scratch.join("auth-stale");
        std::fs::create_dir_all(&stale).unwrap();
        std::fs::write(stale.join("token"), "stale").unwrap();
        std::fs::write(scratch.join("keep.txt"), "keep").unwrap();

        sweep_auth_scratch(&root.path().join("packs")).unwrap();

        assert!(!stale.exists());
        assert!(scratch.join("keep.txt").exists());
    }
}
