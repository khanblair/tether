//! Validation and credentials for one approved GitHub command-line call.

use tether_secrets::Secret;

/// Supplies a GitHub token only after a prepared call has been approved.
pub trait GitCredentialProvider: Send + Sync {
    /// Checks whether a token is stored without reading it.
    fn has_token(&self) -> bool;

    /// Reads the token for the one process that needs it.
    ///
    /// # Errors
    /// Returns a safe error when the token cannot be read.
    fn token(&self) -> Result<Secret, String>;
}

/// The suffix displayed on an approval for a credentialed Git command.
pub(super) const APPROVAL_SUFFIX: &str = " (uses your GitHub login)";

pub(super) fn command_remote(command: &str) -> Result<Option<String>, String> {
    let tokens = tokenize(command)?;
    let subcommand_index = validate_program_and_subcommand(&tokens)?;
    let positionals = validate_options(&tokens[subcommand_index + 1..], &tokens[subcommand_index])?;
    Ok(positionals.first().cloned())
}

/// Returns the git subcommand (`push`, `clone`, and so on) after the usual checks.
pub(super) fn git_subcommand(command: &str) -> Result<String, String> {
    let tokens = tokenize(command)?;
    let index = validate_program_and_subcommand(&tokens)?;
    Ok(tokens[index].clone())
}

#[derive(Clone, Copy)]
struct OptionRule {
    name: &'static str,
    takes_value: bool,
}

const fn option(name: &'static str) -> OptionRule {
    OptionRule {
        name,
        takes_value: false,
    }
}

const fn value_option(name: &'static str) -> OptionRule {
    OptionRule {
        name,
        takes_value: true,
    }
}

const PUSH_OPTIONS: &[OptionRule] = &[
    option("-u"),
    option("--set-upstream"),
    option("-f"),
    option("--force"),
    option("--force-with-lease"),
    option("--tags"),
    option("--follow-tags"),
    option("--all"),
    option("-d"),
    option("--delete"),
    option("-n"),
    option("--dry-run"),
    option("-q"),
    option("--quiet"),
    option("-v"),
    option("--verbose"),
    option("--no-verify"),
];

const PULL_OPTIONS: &[OptionRule] = &[
    option("--rebase"),
    option("--no-rebase"),
    option("-r"),
    option("--ff-only"),
    option("--no-ff"),
    option("--no-edit"),
    option("--tags"),
    option("-q"),
    option("--quiet"),
    option("-v"),
    option("--verbose"),
    value_option("--depth"),
];

const FETCH_OPTIONS: &[OptionRule] = &[
    option("--all"),
    option("-p"),
    option("--prune"),
    option("-t"),
    option("--tags"),
    option("--unshallow"),
    option("-q"),
    option("--quiet"),
    option("-v"),
    option("--verbose"),
    value_option("--depth"),
];

const CLONE_OPTIONS: &[OptionRule] = &[
    value_option("--depth"),
    value_option("-b"),
    value_option("--branch"),
    option("--single-branch"),
    option("--no-tags"),
    option("-q"),
    option("--quiet"),
    option("-v"),
    option("--verbose"),
];

const LS_REMOTE_OPTIONS: &[OptionRule] = &[
    option("--heads"),
    option("--tags"),
    option("--refs"),
    option("-q"),
    option("--quiet"),
];

fn options_for(subcommand: &str) -> &'static [OptionRule] {
    match subcommand {
        "push" => PUSH_OPTIONS,
        "pull" => PULL_OPTIONS,
        "fetch" => FETCH_OPTIONS,
        "clone" => CLONE_OPTIONS,
        "ls-remote" => LS_REMOTE_OPTIONS,
        _ => &[],
    }
}

/// Validates the deliberately narrow command shape allowed with GitHub credentials.
pub(crate) fn validate_command(command: &str) -> Result<(), String> {
    let tokens = tokenize(command)?;
    let subcommand_index = validate_program_and_subcommand(&tokens)?;
    let subcommand = tokens[subcommand_index].as_str();
    let positionals = validate_options(&tokens[subcommand_index + 1..], subcommand)?;
    validate_clone_destination(subcommand, &positionals)
}

fn tokenize(command: &str) -> Result<Vec<String>, String> {
    super::super::router::tokenize(command)
        .map_err(|feature| format!("git_auth only accepts one simple git command: {feature}"))
}

fn validate_program_and_subcommand(tokens: &[String]) -> Result<usize, String> {
    if tokens.first().map(String::as_str) != Some("git") {
        return Err("git_auth requires the program to be exactly git".into());
    }
    if tokens.get(1).is_some_and(|token| token.starts_with('-')) {
        return Err("git_auth does not allow options before the git subcommand".into());
    }
    let Some(index) = tokens
        .iter()
        .skip(1)
        .position(|token| !token.starts_with('-'))
    else {
        return Err("git_auth requires a git subcommand".into());
    };
    let index = index + 1;
    if matches!(
        tokens[index].as_str(),
        "push" | "pull" | "fetch" | "clone" | "ls-remote"
    ) {
        Ok(index)
    } else {
        Err(format!("git_auth does not allow git {}", tokens[index]))
    }
}

fn validate_options(tokens: &[String], subcommand: &str) -> Result<Vec<String>, String> {
    let rules = options_for(subcommand);
    let mut positionals = Vec::new();
    let mut index = 0;
    while let Some(token) = tokens.get(index) {
        if token.starts_with('-') {
            index += validate_option(tokens, index, rules)?;
        } else {
            validate_remote_positional(token)?;
            positionals.push(token.clone());
            index += 1;
        }
    }
    Ok(positionals)
}

fn validate_option(tokens: &[String], index: usize, rules: &[OptionRule]) -> Result<usize, String> {
    let token = &tokens[index];
    let (name, attached) = token
        .split_once('=')
        .map_or((token.as_str(), None), |(name, value)| (name, Some(value)));
    let Some(rule) = rules.iter().find(|rule| rule.name == name) else {
        return Err(format!("git_auth does not allow the git option {token}"));
    };
    if attached.is_some() && (!rule.takes_value || !name.starts_with("--")) {
        return Err(format!("git_auth does not allow the git option {token}"));
    }
    if let Some(value) = attached {
        validate_option_value(value, token)?;
        return Ok(1);
    }
    if !rule.takes_value {
        return Ok(1);
    }
    let value = tokens
        .get(index + 1)
        .ok_or_else(|| format!("git_auth requires a value for the git option {token}"))?;
    if value.starts_with('-') {
        return Err(format!("git_auth rejected the value in {token}"));
    }
    validate_option_value(value, value)?;
    Ok(2)
}

fn validate_remote_positional(token: &str) -> Result<(), String> {
    validate_positional(token)?;
    if token.contains("://") && !token.starts_with("https://github.com/") {
        return Err("git_auth only allows https://github.com/ remotes".into());
    }
    if has_scp_remote(token) {
        return Err("git_auth does not allow scp-style remotes".into());
    }
    Ok(())
}

fn validate_option_value(value: &str, token: &str) -> Result<(), String> {
    let valid = (1..=100).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._/-".contains(&byte));
    if valid {
        Ok(())
    } else {
        Err(format!("git_auth rejected the value in {token}"))
    }
}

fn validate_positional(token: &str) -> Result<(), String> {
    if token.chars().count() > 300 || token.chars().any(char::is_control) || token.starts_with('-')
    {
        return Err(format!("git_auth rejected the positional token {token}"));
    }
    Ok(())
}

fn validate_clone_destination(subcommand: &str, positionals: &[String]) -> Result<(), String> {
    if subcommand != "clone" {
        return Ok(());
    }
    let Some(destination) = positionals.get(1) else {
        return Ok(());
    };
    if destination.chars().count() > 100
        || destination.contains("..")
        || destination.starts_with('/')
        || destination.starts_with('~')
        || destination.contains("://")
        || destination.contains('@')
    {
        return Err(format!(
            "git_auth rejected the clone destination {destination}"
        ));
    }
    Ok(())
}

/// Returns the authenticated command as argv with the trusted guest Git path.
pub(super) fn authenticated_argv(command: &str) -> Result<Vec<String>, String> {
    let tokens = tokenize(command)?;
    validate_command(command)?;
    let mut argv = Vec::with_capacity(tokens.len());
    argv.push("/usr/bin/git".into());
    argv.extend(tokens.into_iter().skip(1));
    Ok(argv)
}

fn has_scp_remote(token: &str) -> bool {
    let Some(at) = token.find('@') else {
        return false;
    };
    token[at + 1..].find([':', '/']).is_some()
}

#[cfg(test)]
mod tests {
    use super::validate_command;

    #[test]
    fn accepts_supported_commands_and_values() {
        for command in [
            "git push -u origin main",
            "git push --force-with-lease origin main",
            "git pull --rebase",
            "git fetch --prune --depth 1",
            "git clone -b main --depth=1 https://github.com/o/r dest",
            "git ls-remote --heads origin",
        ] {
            assert!(validate_command(command).is_ok(), "{command}");
        }
    }

    #[test]
    fn refuses_abbreviations_attached_options_and_bad_values() {
        for command in [
            "git push --upload-p=cmd origin main",
            "git push --rec origin main",
            "git push --conf origin main",
            "git push --force-with-leas origin main",
            "git clone -ckey=value https://github.com/o/r dest",
            "git clone -ccore.x=y https://github.com/o/r dest",
            "git push -uf origin main",
            "git clone --recurse-submodules https://github.com/o/r dest",
            "git fetch --depth",
            "git fetch --depth 'bad value'",
            "git clone --depth -- https://github.com/o/r dest",
            "git fetch --depth 1;rm",
            "git push --",
            "git clone https://github.com/o/r ../x",
            "git clone https://github.com/o/r /tmp/x",
            "git clone https://github.com/o/r ~/x",
            "git clone https://github.com/o/r a@b",
        ] {
            assert!(validate_command(command).is_err(), "{command}");
        }
    }

    #[test]
    fn options_are_not_shared_between_subcommands() {
        for command in [
            "git push --rebase",
            "git pull --force",
            "git fetch --force",
            "git clone --all https://github.com/o/r",
            "git ls-remote --all origin",
        ] {
            assert!(validate_command(command).is_err(), "{command}");
        }
    }
}
