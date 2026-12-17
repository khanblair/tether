use serde_json::{Value, json};

use super::tests::{context, run_call, tools};

fn created_language(format: &str, language: &str) -> Option<String> {
    let tools = tools();
    let (_directory, guard) = context();
    let created = run_call(
        &tools,
        &guard,
        "artifact_create",
        &json!({"title":"A","format":format,"language":language,"content":"body"}),
    )
    .expect("create");
    let created_json: Value = serde_json::from_str(&created.text).expect("create JSON");
    let id = created_json["artifact_id"].as_str().expect("id");
    let read = run_call(&tools, &guard, "artifact_read", &json!({"id":id})).expect("read");
    let read_json: Value = serde_json::from_str(&read.text).expect("read JSON");
    read_json["language"].as_str().map(str::to_owned)
}

#[test]
fn a_language_is_kept_for_code_and_dropped_for_other_formats() {
    assert_eq!(created_language("code", "rust"), Some("rust".into()));
    for format in ["webpage", "document", "slides", "table", "image"] {
        assert_eq!(created_language(format, "html"), None, "{format}");
    }
}
