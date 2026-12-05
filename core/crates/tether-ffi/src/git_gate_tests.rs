use super::*;

#[test]
fn app_and_agent_commits_use_the_same_prose_gate() {
    let (_dir, runtime, project_id, root) = project_runtime();
    git(&root, &["init", "-q", "-b", "main"]);
    runtime
        .set_git_identity("Tether Test".into(), "tether@example.test".into())
        .expect("identity");
    std::fs::write(root.join("note.txt"), "hello\n").expect("file");

    let app_error = runtime
        .commit_changes(project_id.clone(), "Utilize this note".into())
        .expect_err("app commit should be blocked");
    assert!(matches!(
        app_error,
        GitRuntimeError::Blocked { findings }
            if findings.iter().any(|finding| finding.contains("banned-word:utilize"))
    ));

    let handler = GitRuntime::tool_handler(
        &runtime,
        ProjectId::new(project_id.clone()),
        None,
        None,
        None,
    );
    let guard = tether_workspace::PathGuard::new(&root).expect("guard");
    let call = handler
        .prepare(
            "git_commit",
            r#"{"message":"Utilize this note"}"#,
            &PrepareContext { guard: &guard },
        )
        .expect("agent commit call");
    let agent_error = runtime
        .runtime
        .block_on(execute_tool(&handler, &root, call))
        .expect_err("agent commit should be blocked");
    assert!(agent_error.contains("banned-word:utilize"), "{agent_error}");
}
