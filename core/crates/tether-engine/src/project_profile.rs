//! Safe, shallow project stack and command detection.

use std::fs;
use std::path::Path;

const MAX_MANIFEST_BYTES: u64 = 256 * 1024;
const MAX_COMMANDS: usize = 8;

/// The stacks and fixed commands detected at a project folder's top level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectProfile {
    /// Names of the detected project stacks.
    pub stacks: Vec<String>,
    /// Validated commands that are useful for the project.
    pub commands: Vec<String>,
}

/// Detects a project profile without reading below the project folder.
#[must_use]
pub fn detect(root: &Path) -> Option<ProjectProfile> {
    if !is_directory(root) {
        return None;
    }

    let mut profile = ProfileBuilder::default();
    detect_node(root, &mut profile);
    detect_cargo(root, &mut profile);
    detect_gradle(root, &mut profile);
    detect_go(root, &mut profile);
    detect_python(root, &mut profile);
    detect_make(root, &mut profile);
    profile.finish()
}

#[derive(Default)]
struct ProfileBuilder {
    stacks: Vec<String>,
    commands: Vec<String>,
}

impl ProfileBuilder {
    fn stack(&mut self, name: &str) {
        if !self.stacks.iter().any(|stack| stack == name) {
            self.stacks.push(name.to_owned());
        }
    }

    fn command(&mut self, command: String) {
        if self.commands.len() < MAX_COMMANDS {
            self.commands.push(command);
        }
    }

    fn finish(self) -> Option<ProjectProfile> {
        (!self.stacks.is_empty()).then_some(ProjectProfile {
            stacks: self.stacks,
            commands: self.commands,
        })
    }
}

fn detect_node(root: &Path, profile: &mut ProfileBuilder) {
    let Some(bytes) = read_manifest(root, "package.json") else {
        return;
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return;
    };
    let Some(object) = value.as_object() else {
        return;
    };
    profile.stack("Node");
    if has_dependency(object, "vite") {
        profile.stack("Vite");
    }
    let package_manager = package_manager(root);
    for name in ["dev", "start", "build", "test", "lint"] {
        if object
            .get("scripts")
            .and_then(serde_json::Value::as_object)
            .is_some_and(|scripts| scripts.get(name).is_some() && valid_script_name(name))
        {
            profile.command(node_command(package_manager, name));
        }
    }
}

fn detect_cargo(root: &Path, profile: &mut ProfileBuilder) {
    let Some(bytes) = read_manifest(root, "Cargo.toml") else {
        return;
    };
    let Ok(manifest) = toml::from_slice::<toml::Value>(&bytes) else {
        return;
    };
    profile.stack("Rust");
    for command in ["cargo build", "cargo test"] {
        profile.command(command.to_owned());
    }
    if !clippy_excluded(&manifest) {
        profile.command("cargo clippy".to_owned());
    }
}

fn detect_gradle(root: &Path, profile: &mut ProfileBuilder) {
    let manifest = ["build.gradle.kts", "build.gradle"]
        .into_iter()
        .find_map(|name| read_manifest(root, name));
    if manifest.is_none() {
        return;
    }
    profile.stack("Gradle");
    if is_regular_file(root.join("gradlew")) {
        profile.command("./gradlew assembleDebug".to_owned());
        profile.command("./gradlew test".to_owned());
    } else {
        profile.command("gradle build".to_owned());
    }
}

fn detect_go(root: &Path, profile: &mut ProfileBuilder) {
    if read_manifest(root, "go.mod").is_some() {
        profile.stack("Go");
        profile.command("go build ./...".to_owned());
        profile.command("go test ./...".to_owned());
    }
}

fn detect_python(root: &Path, profile: &mut ProfileBuilder) {
    let pyproject = read_manifest(root, "pyproject.toml");
    let requirements = read_manifest(root, "requirements.txt");
    if pyproject.is_none() && requirements.is_none() {
        return;
    }
    profile.stack("Python");
    let has_tests = is_directory(&root.join("tests"));
    let mentions_pytest = [pyproject.as_deref(), requirements.as_deref()]
        .into_iter()
        .flatten()
        .any(|bytes| String::from_utf8_lossy(bytes).contains("pytest"));
    if has_tests || mentions_pytest {
        profile.command("pytest".to_owned());
    }
    if requirements.is_some() {
        profile.command("pip install -r requirements.txt".to_owned());
    }
}

fn detect_make(root: &Path, profile: &mut ProfileBuilder) {
    if read_manifest(root, "Makefile").is_some() {
        profile.stack("Make");
    }
}

fn read_manifest(root: &Path, name: &str) -> Option<Vec<u8>> {
    let path = root.join(name);
    let metadata = fs::symlink_metadata(&path).ok()?;
    if !metadata.file_type().is_file() || metadata.len() > MAX_MANIFEST_BYTES {
        return None;
    }
    fs::read(path).ok()
}

fn is_regular_file(path: impl AsRef<Path>) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_file())
}

fn is_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_dir())
}

fn package_manager(root: &Path) -> &'static str {
    if is_regular_file(root.join("pnpm-lock.yaml")) {
        "pnpm"
    } else if is_regular_file(root.join("bun.lock")) || is_regular_file(root.join("bun.lockb")) {
        "bun"
    } else if is_regular_file(root.join("yarn.lock")) {
        "yarn"
    } else {
        "npm"
    }
}

fn has_dependency(object: &serde_json::Map<String, serde_json::Value>, name: &str) -> bool {
    ["dependencies", "devDependencies"]
        .into_iter()
        .any(|group| {
            object
                .get(group)
                .and_then(serde_json::Value::as_object)
                .is_some_and(|dependencies| dependencies.contains_key(name))
        })
}

fn valid_script_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'_' | b'-'))
}

fn node_command(package_manager: &str, name: &str) -> String {
    if matches!(name, "start" | "test") {
        format!("{package_manager} {name}")
    } else {
        format!("{package_manager} run {name}")
    }
}

fn clippy_excluded(manifest: &toml::Value) -> bool {
    excluded_in(manifest.get("exclude"))
        || manifest
            .get("workspace")
            .and_then(|workspace| workspace.get("exclude"))
            .is_some_and(|value| excluded_in(Some(value)))
}

fn excluded_in(value: Option<&toml::Value>) -> bool {
    value
        .and_then(toml::Value::as_array)
        .is_some_and(|items| items.iter().any(|item| item.as_str() == Some("clippy")))
}
