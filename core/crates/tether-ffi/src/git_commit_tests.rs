use super::*;

#[test]
fn commit_message_prose_is_a_blocking_gate_finding() {
    let findings = super::super::CommitProseGate.check(&CommitInput {
        message: "Utilize this change".into(),
        staged_diff: String::new(),
        changed_paths: Vec::new(),
    });
    assert_ne!(findings, [] as [tether_engine::GateFinding; 0]);
    assert!(
        findings
            .iter()
            .all(|finding| finding.severity == GateSeverity::Block)
    );
}

#[test]
fn commit_changes_commits_staged_files_with_saved_identity() {
    let (_dir, runtime, project_id, root) = project_runtime();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["config", "user.name", "T"]);
    git(&root, &["config", "user.email", "t@example.test"]);
    runtime
        .set_git_identity("Tether Test".into(), "tether@example.test".into())
        .expect("identity");
    std::fs::write(root.join("base.txt"), "base\n").expect("base file");
    git(&root, &["add", "base.txt"]);
    git(&root, &["commit", "-q", "-m", "base"]);
    std::fs::write(root.join("note.txt"), "hello\n").expect("file");
    git(&root, &["add", "note.txt"]);

    let id = runtime
        .commit_changes(project_id.clone(), "Update staged note".into())
        .expect("commit");

    assert_ne!(id, "");
    assert_eq!(
        runtime.git_log(&project_id, 1).expect("log")[0].subject,
        "Update staged note"
    );
}

#[test]
fn commit_changes_stages_all_changes_when_nothing_is_staged() {
    let (_dir, runtime, project_id, root) = project_runtime();
    git(&root, &["init", "-q", "-b", "main"]);
    runtime
        .set_git_identity("Tether Test".into(), "tether@example.test".into())
        .expect("identity");
    std::fs::write(root.join("note.txt"), "hello\n").expect("file");

    runtime
        .commit_changes(project_id.clone(), "Add note".into())
        .expect("commit");

    assert_eq!(runtime.git_status(&project_id).expect("status"), Vec::new());
    assert_eq!(
        runtime.git_log(&project_id, 1).expect("log")[0].subject,
        "Add note"
    );
}

#[test]
fn commit_changes_returns_blocking_findings_without_creating_a_commit() {
    let (_dir, runtime, project_id, root) = project_runtime();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["config", "user.name", "T"]);
    git(&root, &["config", "user.email", "t@example.test"]);
    runtime
        .set_git_identity("Tether Test".into(), "tether@example.test".into())
        .expect("identity");
    std::fs::write(root.join("base.txt"), "base\n").expect("base file");
    git(&root, &["add", "base.txt"]);
    git(&root, &["commit", "-q", "-m", "base"]);
    std::fs::write(root.join("note.txt"), "hello\n").expect("file");
    git(&root, &["add", "note.txt"]);

    let error = runtime
        .commit_changes(project_id.clone(), "Utilize this note".into())
        .expect_err("banned word should block");

    assert!(
        matches!(error, GitRuntimeError::Blocked { findings } if findings.iter().any(|finding| finding.contains("banned-word:utilize")))
    );
    assert_eq!(git_output(&root, &["rev-list", "--count", "HEAD"]), "1");
}

#[test]
fn commit_changes_allows_quality_warnings() {
    let (_dir, runtime, project_id, root) = project_runtime();
    git(&root, &["init", "-q", "-b", "main"]);
    runtime
        .set_git_identity("Tether Test".into(), "tether@example.test".into())
        .expect("identity");
    let source = (0..55)
        .map(|line| format!("let value_{line} = {line};"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(
        root.join("warning.rs"),
        format!("fn warning() {{\n{source}\n}}\n"),
    )
    .expect("file");

    runtime
        .commit_changes(project_id.clone(), "Add warning example".into())
        .expect("warning should not block");

    assert_eq!(
        runtime.git_log(&project_id, 1).expect("log")[0].subject,
        "Add warning example"
    );
}

#[test]
fn commit_changes_requires_a_saved_identity() {
    let (_dir, runtime, project_id, root) = project_runtime();
    git(&root, &["init", "-q", "-b", "main"]);
    std::fs::write(root.join("note.txt"), "hello\n").expect("file");

    let error = runtime
        .commit_changes(project_id.clone(), "Add note".into())
        .expect_err("identity should be required");

    assert!(matches!(error, GitRuntimeError::NoIdentity));
}

#[test]
fn commit_changes_rejects_an_empty_message() {
    let (_dir, runtime, project_id, root) = project_runtime();
    git(&root, &["init", "-q", "-b", "main"]);

    let error = runtime
        .commit_changes(project_id, "  ".into())
        .expect_err("empty message should be rejected");

    assert!(matches!(error, GitRuntimeError::EmptyMessage));
}

#[test]
fn draft_commit_message_uses_unstaged_changes() {
    let (_dir, runtime, project_id, root) = project_runtime();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["config", "user.name", "T"]);
    git(&root, &["config", "user.email", "t@example.test"]);
    std::fs::write(root.join("base.txt"), "base\n").expect("base file");
    git(&root, &["add", "base.txt"]);
    git(&root, &["commit", "-q", "-m", "base"]);
    std::fs::write(root.join("note.txt"), "hello\n").expect("file");

    let draft = runtime.draft_commit_message(&project_id).expect("draft");

    assert_ne!(draft, "");
}
