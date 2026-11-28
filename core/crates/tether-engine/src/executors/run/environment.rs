use std::sync::Arc;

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

pub(super) fn extra_env(
    provider: &GitIdentityProvider,
    token: Option<&Secret>,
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
    if let Some(token) = token.and_then(|token| token.expose_text().ok()) {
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
            ("TETHER_GIT_TOKEN".into(), token.into()),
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
    use super::{GitIdentityProvider, extra_env, repository_env};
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
        let token = tether_secrets::Secret::from_text("github-token-12345");
        let environment = extra_env(&provider, Some(&token));
        assert_eq!(
            env_value(&environment, "GIT_ASKPASS"),
            Some("/usr/local/bin/tether-askpass")
        );
        assert_eq!(
            env_value(&environment, "TETHER_GIT_TOKEN"),
            Some("github-token-12345")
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
        assert!(env_value(&normal, "TETHER_GIT_TOKEN").is_none());
    }
}
