use std::sync::Arc;

use tether_vcs::Identity;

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

pub(super) fn extra_env(provider: &GitIdentityProvider) -> Vec<(String, String)> {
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
    environment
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
    use super::{GitIdentityProvider, extra_env};
    use tether_vcs::Identity;

    fn env_value<'a>(environment: &'a [(String, String)], name: &str) -> Option<&'a str> {
        environment
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    #[test]
    fn always_sets_prompt_and_safe_directory_values() {
        let provider: GitIdentityProvider = std::sync::Arc::new(|| None);

        let environment = extra_env(&provider);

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

        let environment = extra_env(&provider);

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

            let environment = extra_env(&provider);

            assert!(env_value(&environment, "GIT_AUTHOR_NAME").is_none());
            assert!(env_value(&environment, "GIT_AUTHOR_EMAIL").is_none());
        }
    }
}
