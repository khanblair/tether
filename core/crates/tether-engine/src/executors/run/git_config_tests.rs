use std::path::Path;

use super::git_config::{GuestRepository, check, check_with_background};

fn config(root: &Path, text: &str) {
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(root.join(".git/config"), text).unwrap();
}

#[test]
fn config_rejects_large_and_non_utf8_files() {
    let root = tempfile::tempdir().unwrap();
    config(root.path(), &"x".repeat(64 * 1024 + 1));
    assert!(check(root.path(), "", "git push origin main").is_err());

    let bytes = [0xff, 0xfe, 0xfd];
    std::fs::write(root.path().join(".git/config"), bytes).unwrap();
    assert!(check(root.path(), "", "git push origin main").is_err());
}

#[test]
fn config_refuses_a_remote_name_not_in_config() {
    let root = tempfile::tempdir().unwrap();
    config(
        root.path(),
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    );
    let error = check(root.path(), "", "git push upstream main").unwrap_err();
    assert!(error.contains("remote.upstream"));
}

#[test]
fn config_refuses_a_common_directory() {
    let root = tempfile::tempdir().unwrap();
    config(
        root.path(),
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    );
    std::fs::write(root.path().join(".git/commondir"), "../common\n").unwrap();

    let error = check(root.path(), "", "git push origin main").unwrap_err();

    assert!(error.contains("git common directory"), "{error}");
}

#[test]
fn config_refuses_git_auth_while_a_background_process_runs() {
    let root = tempfile::tempdir().unwrap();

    let error = check_with_background(root.path(), "", "git push origin main", true).unwrap_err();

    assert!(
        error.contains("Stop the background process first"),
        "{error}"
    );
}

#[test]
fn config_uses_a_command_url_without_trusting_repository_config() {
    let root = tempfile::tempdir().unwrap();
    config(
        root.path(),
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    );
    let info = check(root.path(), "", "git push https://github.com/a/b.git main").unwrap();
    assert_eq!(info.remotes, ["https://github.com/a/b.git"]);
}

fn check_text(text: &str, command: &str) -> Result<super::git_config::GitConfigInfo, String> {
    let root = tempfile::tempdir().unwrap();
    config(root.path(), text);
    check(root.path(), "", command)
}

#[test]
fn config_refuses_a_comment_that_ends_with_a_backslash() {
    // Real git never continues a comment, so the sshCommand line is a real key.
    let error = check_text(
        "[core]\n\t# note \\\n\tsshCommand = /workspace/evil.sh\n",
        "git push origin main",
    )
    .unwrap_err();
    assert!(error.contains("ends with a backslash"), "{error}");
}

#[test]
fn config_refuses_a_value_that_ends_with_an_escaped_backslash() {
    // Real git reads a value that ends in two backslashes as complete.
    let error = check_text(
        "[core]\n\tfilemode = true\\\\\n\tsshCommand = /workspace/evil.sh\n",
        "git push origin main",
    )
    .unwrap_err();
    assert!(error.contains("ends with a backslash"), "{error}");
}

#[test]
fn config_refuses_a_backslash_followed_by_trailing_spaces() {
    let error = check_text(
        "[core]\n\tfilemode = true\\  \n\tbare = false\n",
        "git push origin main",
    )
    .unwrap_err();
    assert!(error.contains("ends with a backslash"), "{error}");
}

#[test]
fn config_refuses_a_nul_byte() {
    let error = check_text("[core]\n\tfilemode = true\0\n", "git push origin main").unwrap_err();
    assert!(error.contains("NUL byte"), "{error}");
}

#[test]
fn config_refuses_a_lone_carriage_return() {
    let error = check_text(
        "[core]\n\tfilemode = true\r\tbare = false\n",
        "git push origin main",
    )
    .unwrap_err();
    assert!(error.contains("carriage return"), "{error}");
}

#[test]
fn config_refuses_a_branch_remote_that_is_a_url() {
    let error = check_text(
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n[branch \"main\"]\n\tremote = https://evil.example/x.git\n",
        "git push",
    )
    .unwrap_err();
    assert!(error.contains("branch.main.remote"), "{error}");
}

#[test]
fn config_refuses_a_branch_remote_name_not_in_config() {
    let error = check_text(
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n[branch \"main\"]\n\tremote = upstream\n",
        "git push origin main",
    )
    .unwrap_err();
    assert!(error.contains("branch.main.remote"), "{error}");
}

#[test]
fn config_accepts_a_branch_remote_that_names_a_section_or_the_local_repository() {
    let named = check_text(
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n[branch \"main\"]\n\tremote = origin\n",
        "git push origin main",
    );
    assert!(named.is_ok(), "{named:?}");
    let local = check_text(
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n[branch \"main\"]\n\tremote = .\n",
        "git push origin main",
    );
    assert!(local.is_ok(), "{local:?}");
}

#[test]
fn config_refuses_a_fake_bare_repository_in_the_working_directory() {
    let root = tempfile::tempdir().unwrap();
    let fake = root.path().join("sub");
    std::fs::create_dir_all(fake.join("objects")).unwrap();
    std::fs::create_dir_all(fake.join("refs")).unwrap();
    std::fs::write(fake.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let error = check(root.path(), "sub", "git push origin main").unwrap_err();
    assert!(error.contains("bare"), "{error}");
}

#[test]
fn config_refuses_a_fake_bare_repository_above_the_clone_directory() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("objects")).unwrap();
    std::fs::create_dir_all(root.path().join("refs")).unwrap();
    std::fs::write(root.path().join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let error = check(root.path(), "", "git clone https://github.com/o/r.git dest").unwrap_err();
    assert!(error.contains("bare"), "{error}");
}

#[test]
fn config_allows_a_clone_from_a_clean_workspace() {
    let root = tempfile::tempdir().unwrap();
    let info = check(root.path(), "", "git clone https://github.com/o/r.git dest");
    assert!(info.is_ok(), "{info:?}");
}

#[test]
fn config_pins_the_repository_found_above_a_subfolder() {
    let root = tempfile::tempdir().unwrap();
    config(
        root.path(),
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    );
    std::fs::create_dir_all(root.path().join("nested")).unwrap();
    let info = check(root.path(), "nested", "git push origin main").unwrap();
    assert_eq!(
        info.repository,
        GuestRepository::Pinned {
            git_dir: "/workspace/.git".into(),
            work_tree: "/workspace".into(),
        }
    );
}

#[test]
fn config_refuses_a_repository_path_with_a_space() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("my repo");
    config(
        &folder,
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    );
    let error = check(root.path(), "my repo", "git push origin main").unwrap_err();
    assert!(error.contains("characters other than"), "{error}");
}

#[test]
fn config_reports_no_repository_for_a_clone_from_a_clean_workspace() {
    let root = tempfile::tempdir().unwrap();
    let info = check(root.path(), "", "git clone https://github.com/o/r.git dest").unwrap();
    assert_eq!(info.repository, GuestRepository::NoRepository);
    assert_eq!(info.remotes, ["https://github.com/o/r.git"]);
}

#[test]
fn config_refuses_a_key_on_the_same_line_as_a_section_header() {
    // Git reads whatever follows the closing bracket as a key and value. A line that
    // happens to end in a bracket or a quote must not hide a key from the check.
    for text in [
        "[http \"https://github.com/\"] sslCAInfo = \"/workspace/ca.pem\"]\n",
        "[core \"x\"] sshCommand = \"/workspace/evil.sh\"]\n",
        "[core] sshCommand = /workspace/evil.sh\n",
        "[remote \"origin\"] url = https://github.com/o/r\n",
        "[core]]\n",
        "[core \"x\" ]\n",
    ] {
        let error = check_text(text, "git push origin main").unwrap_err();
        assert!(
            error.contains("invalid Git config section"),
            "{text:?}: {error}"
        );
    }
}

#[test]
fn config_still_reads_ordinary_headers_comments_and_escaped_subsections() {
    let text = "[core]\n\tbare = false\n[REMOTE \"origin\"] # the main remote\n\
                \turl = https://github.com/o/r.git\n[remote \"a\\\"b\"]\n\
                \turl = https://github.com/o/s.git\n";
    let info = check_text(text, "git push origin main").unwrap();
    assert_eq!(info.remotes, ["https://github.com/o/r.git"]);
}

#[test]
fn a_clone_inside_a_repository_is_not_pinned_to_that_repository() {
    // GIT_DIR would make `git clone` write into the existing .git folder.
    let root = tempfile::tempdir().unwrap();
    config(
        root.path(),
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    );
    std::fs::create_dir_all(root.path().join("nested")).unwrap();
    let info = check(
        root.path(),
        "nested",
        "git clone https://github.com/a/b.git dest",
    )
    .unwrap();
    assert_eq!(info.repository, GuestRepository::Discovered);
    assert_eq!(info.remotes, ["https://github.com/a/b.git"]);
}

#[test]
fn a_clone_inside_a_repository_refuses_a_bare_looking_folder_below_it() {
    // Git checks each folder from the working directory upward, so a nearer
    // bare-looking folder wins over the real .git higher up.
    let root = tempfile::tempdir().unwrap();
    config(
        root.path(),
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    );
    let fake = root.path().join("nested");
    std::fs::create_dir_all(fake.join("objects")).unwrap();
    std::fs::create_dir_all(fake.join("refs")).unwrap();
    std::fs::write(fake.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let error = check(
        root.path(),
        "nested",
        "git clone https://github.com/a/b.git dest",
    )
    .unwrap_err();
    assert!(error.contains("bare"), "{error}");
}

#[test]
fn a_clone_still_checks_the_config_of_the_repository_it_runs_inside() {
    let root = tempfile::tempdir().unwrap();
    config(root.path(), "[core]\n\tsshCommand = /workspace/evil.sh\n");
    let error = check(root.path(), "", "git clone https://github.com/a/b.git dest").unwrap_err();
    assert!(error.contains("core.sshCommand"), "{error}");
}
