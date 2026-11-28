use std::fs;
use std::path::Path;

use super::project_profile::detect;

#[derive(Clone, Copy)]
struct Case {
    setup: fn(&Path),
    stacks: &'static [&'static str],
    commands: &'static [&'static str],
}

const CASES: [Case; 9] = [
    Case {
        setup: setup_node,
        stacks: &["Node"],
        commands: &["npm run dev", "npm run build", "npm test"],
    },
    Case {
        setup: setup_rust,
        stacks: &["Rust"],
        commands: &["cargo build", "cargo test", "cargo clippy"],
    },
    Case {
        setup: setup_gradle_wrapper,
        stacks: &["Gradle"],
        commands: &["./gradlew assembleDebug", "./gradlew test"],
    },
    Case {
        setup: setup_gradle,
        stacks: &["Gradle"],
        commands: &["gradle build"],
    },
    Case {
        setup: setup_go,
        stacks: &["Go"],
        commands: &["go build ./...", "go test ./..."],
    },
    Case {
        setup: setup_python_tests,
        stacks: &["Python"],
        commands: &["pytest"],
    },
    Case {
        setup: setup_requirements,
        stacks: &["Python"],
        commands: &["pytest", "pip install -r requirements.txt"],
    },
    Case {
        setup: setup_make,
        stacks: &["Make"],
        commands: &[],
    },
    Case {
        setup: setup_two_stacks,
        stacks: &["Node", "Go"],
        commands: &["npm run build", "go build ./...", "go test ./..."],
    },
];

#[test]
fn detects_each_supported_stack_from_top_level_files() {
    for case in CASES {
        let directory = tempfile::tempdir().expect("temporary directory");
        (case.setup)(directory.path());
        assert_profile(directory.path(), case.stacks, case.commands);
    }
}

#[test]
fn detects_vite_and_lockfile_package_managers() {
    for (lockfile, manager) in [
        ("pnpm-lock.yaml", "pnpm"),
        ("bun.lock", "bun"),
        ("bun.lockb", "bun"),
        ("yarn.lock", "yarn"),
    ] {
        let directory = tempfile::tempdir().expect("temporary directory");
        fs::write(
            directory.path().join("package.json"),
            r#"{"scripts":{"start":"unsafe"},"devDependencies":{"vite":"1"}}"#,
        )
        .expect("package");
        fs::write(directory.path().join(lockfile), "").expect("lockfile");
        let profile = detect(directory.path()).expect("profile");
        assert_eq!(profile.stacks, ["Node", "Vite"]);
        assert_eq!(profile.commands, [format!("{manager} start")]);
    }
}

#[test]
fn ignores_bad_manifests_and_unsafe_package_entries() {
    let directory = tempfile::tempdir().expect("temporary directory");
    fs::write(directory.path().join("package.json"), "not json").expect("invalid JSON");
    assert!(detect(directory.path()).is_none());

    fs::write(
        directory.path().join("package.json"),
        format!(
            "{{\"scripts\":{{\"build\":\"{}\",\"bad name\":\"bad\",\"<img>\":\"bad\"}}}}",
            "injection"
        ),
    )
    .expect("scripts");
    let profile = detect(directory.path()).expect("profile");
    assert_eq!(profile.commands, ["npm run build"]);
    assert!(!format!("{profile:?}").contains("injection"));

    fs::write(
        directory.path().join("Cargo.toml"),
        "exclude = [\"clippy\"]",
    )
    .expect("cargo manifest");
    let profile = detect(directory.path()).expect("profile");
    assert_eq!(
        profile.commands,
        ["npm run build", "cargo build", "cargo test"]
    );
}

#[test]
fn ignores_oversized_empty_and_nested_files() {
    let directory = tempfile::tempdir().expect("temporary directory");
    assert!(detect(directory.path()).is_none());
    fs::create_dir(directory.path().join("nested")).expect("nested directory");
    fs::write(
        directory.path().join("nested/package.json"),
        r#"{"scripts":{"build":"bad"}}"#,
    )
    .expect("nested package");
    assert!(detect(directory.path()).is_none());

    fs::write(
        directory.path().join("package.json"),
        vec![b'a'; 256 * 1024 + 1],
    )
    .expect("oversized package");
    assert!(detect(directory.path()).is_none());
}

#[cfg(unix)]
#[test]
fn does_not_follow_a_symlinked_manifest() {
    use std::os::unix::fs::symlink;

    let directory = tempfile::tempdir().expect("temporary directory");
    let outside = tempfile::tempdir().expect("outside directory");
    fs::write(
        outside.path().join("package.json"),
        r#"{"scripts":{"build":"do not run this"}}"#,
    )
    .expect("outside package");
    symlink(
        outside.path().join("package.json"),
        directory.path().join("package.json"),
    )
    .expect("package symlink");
    assert!(detect(directory.path()).is_none());
}

#[test]
fn caps_commands_without_copying_script_bodies() {
    let directory = tempfile::tempdir().expect("temporary directory");
    fs::write(
        directory.path().join("package.json"),
        r#"{"scripts":{"dev":"unsafe","start":"unsafe","build":"unsafe","test":"unsafe","lint":"unsafe"}}"#,
    )
    .expect("package");
    fs::write(
        directory.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"1\"\n",
    )
    .expect("cargo manifest");
    fs::write(directory.path().join("go.mod"), "module demo").expect("go manifest");
    fs::write(directory.path().join("build.gradle"), "plugins {}").expect("gradle manifest");

    let profile = detect(directory.path()).expect("profile");
    assert_eq!(profile.commands.len(), 8);
    assert_eq!(profile.commands[0], "npm run dev");
    assert_eq!(profile.commands[4], "npm run lint");
    assert_eq!(profile.commands[7], "cargo clippy");
    assert!(
        profile
            .commands
            .iter()
            .all(|command| !command.contains("unsafe"))
    );
}

fn assert_profile(root: &Path, stacks: &[&str], commands: &[&str]) {
    let profile = detect(root).expect("profile");
    assert_eq!(profile.stacks, stacks);
    assert_eq!(profile.commands, commands);
}

fn setup_node(root: &Path) {
    fs::write(
        root.join("package.json"),
        r#"{"scripts":{"dev":"unsafe","build":"unsafe","test":"unsafe"}}"#,
    )
    .expect("package");
}

fn setup_rust(root: &Path) {
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"1\"",
    )
    .expect("cargo manifest");
}

fn setup_gradle_wrapper(root: &Path) {
    fs::write(root.join("build.gradle.kts"), "plugins {}").expect("gradle manifest");
    fs::write(root.join("gradlew"), "#!/bin/sh").expect("gradle wrapper");
}

fn setup_gradle(root: &Path) {
    fs::write(root.join("build.gradle"), "plugins {}").expect("gradle manifest");
}

fn setup_go(root: &Path) {
    fs::write(root.join("go.mod"), "module demo").expect("go manifest");
}

fn setup_python_tests(root: &Path) {
    fs::write(root.join("pyproject.toml"), "[project]\nname = \"demo\"").expect("python manifest");
    fs::create_dir(root.join("tests")).expect("tests directory");
}

fn setup_requirements(root: &Path) {
    fs::write(root.join("requirements.txt"), "pytest\nrequests\n").expect("requirements");
}

fn setup_make(root: &Path) {
    fs::write(root.join("Makefile"), "all:\n").expect("makefile");
}

fn setup_two_stacks(root: &Path) {
    fs::write(
        root.join("package.json"),
        r#"{"scripts":{"build":"unsafe"}}"#,
    )
    .expect("package");
    setup_go(root);
}
