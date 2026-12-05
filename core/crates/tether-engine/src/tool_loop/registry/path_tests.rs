use serde_json::json;

use super::tests::file_call;

#[tokio::test]
async fn instruction_path_forms_cannot_skip_the_prose_gate() {
    let paths = [
        "./TETHER.md",
        "TETHER.md/",
        "sub/../TETHER.md",
        "sub\\..\\TETHER.md",
    ];
    let tools = ["write_file", "edit_file", "multi_edit"];
    for (path, tool) in paths
        .iter()
        .flat_map(|path| tools.iter().map(move |tool| (*path, *tool)))
    {
        assert_instruction_path_form(path, tool).await;
    }
}

async fn assert_instruction_path_form(path: &str, tool: &str) {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("sub")).unwrap();
    std::fs::write(root.path().join("TETHER.md"), "Use a clear plan.\n").unwrap();
    let args = match tool {
        "write_file" => json!({"path":path,"text":"Use a robust plan.\n"}),
        "edit_file" => json!({"path":path,"old":"clear","new":"robust"}),
        _ => json!({"path":path,"edits":[{"old":"clear","new":"robust"}]}),
    };
    let error = file_call(root.path(), tool, args).await.unwrap_err();
    if path == "TETHER.md/" {
        assert!(error.contains("banned-word:robust"), "{tool} {error}");
    }
    assert_eq!(
        std::fs::read_to_string(root.path().join("TETHER.md")).unwrap(),
        "Use a clear plan.\n",
        "{tool} {path}"
    );
}

#[tokio::test]
async fn a_nested_tether_document_is_not_subject_to_the_root_prose_gate() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("docs")).unwrap();
    file_call(
        root.path(),
        "write_file",
        json!({"path":"docs/TETHER.md","text":"Use a robust plan.\n"}),
    )
    .await
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(root.path().join("docs/TETHER.md")).unwrap(),
        "Use a robust plan.\n"
    );
}
