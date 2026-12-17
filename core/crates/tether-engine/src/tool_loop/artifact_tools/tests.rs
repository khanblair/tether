use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tether_types::{PermissionMode, SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use super::{
    ArtifactInfo, ArtifactSource, ArtifactText, ArtifactToolError, ArtifactTools, NewArtifact,
};
use crate::permissions::{Decision, Effect, PermissionRequest, decide};
use crate::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler};

#[derive(Default)]
struct FakeSource {
    artifacts: Mutex<HashMap<String, FakeArtifact>>,
}

struct FakeArtifact {
    title: String,
    format: String,
    language: Option<String>,
    text: String,
    version: u64,
}

impl ArtifactSource for FakeSource {
    fn create(&self, new: NewArtifact) -> Result<ArtifactInfo, ArtifactToolError> {
        if new.format == "slides" && is_empty_deck(&new.text) {
            return Err(ArtifactToolError::Invalid(
                "A deck needs at least one slide.".into(),
            ));
        }
        let id = format!(
            "artifact-{}",
            self.artifacts.lock().expect("lock").len() + 1
        );
        self.artifacts.lock().expect("lock").insert(
            id.clone(),
            FakeArtifact {
                title: new.title.clone(),
                format: new.format.clone(),
                language: new.language,
                text: new.text,
                version: 1,
            },
        );
        Ok(ArtifactInfo {
            id,
            title: new.title,
            format: new.format,
            version: 1,
        })
    }

    fn update(
        &self,
        id: &str,
        expected_version: u64,
        text: &str,
        _note: Option<&str>,
    ) -> Result<ArtifactInfo, ArtifactToolError> {
        let mut artifacts = self.artifacts.lock().expect("lock");
        let artifact = artifacts.get_mut(id).ok_or(ArtifactToolError::NotFound)?;
        if artifact.version != expected_version {
            return Err(ArtifactToolError::Conflict {
                current_version: artifact.version,
            });
        }
        artifact.version += 1;
        artifact.text = text.to_owned();
        Ok(ArtifactInfo {
            id: id.to_owned(),
            title: artifact.title.clone(),
            format: artifact.format.clone(),
            version: artifact.version,
        })
    }

    fn read(&self, id: &str) -> Result<ArtifactText, ArtifactToolError> {
        let artifacts = self.artifacts.lock().expect("lock");
        let artifact = artifacts.get(id).ok_or(ArtifactToolError::NotFound)?;
        Ok(ArtifactText {
            info: ArtifactInfo {
                id: id.to_owned(),
                title: artifact.title.clone(),
                format: artifact.format.clone(),
                version: artifact.version,
            },
            language: artifact.language.clone(),
            text: artifact.text.clone(),
        })
    }
}

fn is_empty_deck(text: &str) -> bool {
    text.trim().is_empty()
        || text
            .lines()
            .all(|line| line.trim().is_empty() || line.trim() == "---")
}

pub(super) fn tools() -> ArtifactTools {
    ArtifactTools::new(
        Arc::new(FakeSource::default()),
        "project".into(),
        "session".into(),
    )
}

pub(super) fn context() -> (tempfile::TempDir, PathGuard) {
    let directory = tempfile::tempdir().expect("tempdir");
    let guard = PathGuard::new(directory.path()).expect("guard");
    (directory, guard)
}

pub(super) fn prepare<'a>(
    tools: &'a ArtifactTools,
    guard: &'a PathGuard,
    name: &str,
    arguments: &Value,
) -> Result<PreparedCall, String> {
    tools.prepare(
        name,
        &serde_json::to_string(arguments).expect("arguments"),
        &PrepareContext { guard },
    )
}

fn execute<'a>(
    tools: &'a ArtifactTools,
    call: PreparedCall,
    guard: &'a PathGuard,
) -> Result<crate::ToolOutput, String> {
    let session_id = SessionId::new("session");
    let tool_call_id = ToolCallId::new("call");
    let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(tools.execute(
            call,
            ExecuteContext {
                session_id: &session_id,
                tool_call_id: &tool_call_id,
                cancel: CancellationToken::new(),
                sink: None,
                guard,
                before_edit: &mut before_edit,
            },
        ))
}

#[test]
fn specs_list_only_the_three_artifact_tools() {
    let names = tools()
        .specs()
        .into_iter()
        .map(|spec| spec.name)
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        ["artifact_create", "artifact_update", "artifact_read"]
    );
    let create: Value =
        serde_json::from_str(&tools().specs()[0].input_schema_json).expect("schema");
    assert_eq!(create["required"], json!(["title", "format", "content"]));
    assert_eq!(create["additionalProperties"], false);
    assert_eq!(
        create["properties"]["format"]["enum"],
        json!(["document", "slides", "webpage", "image", "code", "table"])
    );
}

#[test]
fn artifact_create_description_rejects_working_folder_copies_and_app_previews() {
    let description = &tools().specs()[0].description;
    assert!(description.contains("Do not use it to copy files from the working folder"));
    assert!(!description.contains("or build something"));
}

#[test]
fn artifact_create_description_explains_decks_and_promises_no_office_export() {
    let description = &tools().specs()[0].description;

    assert!(description.contains("slides is a Markdown deck"));
    for word in ["PowerPoint", "Word", "Excel", "PDF"] {
        assert!(!description.contains(word), "{word}");
    }
}

#[test]
fn artifact_create_stores_a_slide_deck() {
    let tools = tools();
    let (_directory, guard) = context();
    let created = run_call(
        &tools,
        &guard,
        "artifact_create",
        &json!({"title":"Deck","format":"slides","content":"# Title\n\nBody"}),
    )
    .expect("create");
    let value: Value = serde_json::from_str(&created.text).expect("result");

    assert_eq!(value["format"], "slides");
    assert_eq!(value["artifact_id"], "artifact-1");
}

#[test]
fn artifact_create_reports_an_empty_slide_deck() {
    let tools = tools();
    let (_directory, guard) = context();
    let error = run_call(
        &tools,
        &guard,
        "artifact_create",
        &json!({"title":"Deck","format":"slides","content":""}),
    )
    .expect_err("empty deck");

    assert_eq!(error, "A deck needs at least one slide.");
}

#[test]
fn artifact_create_reports_a_separator_only_slide_deck() {
    let tools = tools();
    let (_directory, guard) = context();
    let error = run_call(
        &tools,
        &guard,
        "artifact_create",
        &json!({"title":"Deck","format":"slides","content":"---"}),
    )
    .expect_err("separator-only deck");

    assert_eq!(error, "A deck needs at least one slide.");
}

#[test]
fn prepare_rejects_invalid_artifact_arguments() {
    let tools = tools();
    let (_directory, guard) = context();
    let invalid = [
        (
            "artifact_create",
            json!({"format":"document","content":"body"}),
            "title",
        ),
        (
            "artifact_create",
            json!({"title":"A","format":"unknown","content":"body"}),
            "format",
        ),
        (
            "artifact_create",
            json!({"title":"A","format":"code","language":"x".repeat(33),"content":"body"}),
            "language",
        ),
        (
            "artifact_create",
            json!({"title":"A".repeat(121),"format":"document","content":"body"}),
            "title",
        ),
        (
            "artifact_update",
            json!({"id":"a","content":"body"}),
            "expected_version",
        ),
    ];
    for (name, arguments, expected) in invalid {
        assert!(
            prepare(&tools, &guard, name, &arguments)
                .expect_err(expected)
                .contains(expected),
            "{name}: {arguments}"
        );
    }
}

#[test]
fn artifact_calls_return_json_and_conflicts() {
    let tools = tools();
    let (_directory, guard) = context();
    let created = run_call(
        &tools,
        &guard,
        "artifact_create",
        &json!({"title":"Notes","format":"document","content":"first"}),
    )
    .expect("create");
    let created_json: Value = serde_json::from_str(&created.text).expect("create JSON");
    assert_eq!(created_json["version"], 1);
    assert_eq!(created_json["title"], "Notes");
    let id = created_json["artifact_id"].as_str().expect("id").to_owned();

    let updated = run_call(
        &tools,
        &guard,
        "artifact_update",
        &json!({"id":id,"content":"second","expected_version":1}),
    )
    .expect("update");
    assert_eq!(
        serde_json::from_str::<Value>(&updated.text).expect("update JSON")["version"],
        2
    );

    let conflict = run_call(
        &tools,
        &guard,
        "artifact_update",
        &json!({"id":id,"content":"stale","expected_version":1}),
    )
    .expect_err("conflict");
    assert_eq!(
        conflict,
        "The person changed this artifact: it is now version 2. Call artifact_read, keep their changes, then call artifact_update with expected_version 2."
    );

    let read = run_call(&tools, &guard, "artifact_read", &json!({"id":id})).expect("read");
    let read_json: Value = serde_json::from_str(&read.text).expect("read JSON");
    assert_eq!(read_json["content"], "second");
    assert_eq!(read_json["total_bytes"], 6);
    assert_eq!(read_json["offset"], 0);
    assert_eq!(read_json["next_offset"], Value::Null);
    assert!(read_json.get("language").is_none());
}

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

pub(super) fn run_call(
    tools: &ArtifactTools,
    guard: &PathGuard,
    name: &str,
    arguments: &Value,
) -> Result<crate::ToolOutput, String> {
    let call = prepare(tools, guard, name, arguments)?;
    execute(tools, call, guard)
}

#[test]
fn artifact_effects_are_allowed_in_every_permission_mode() {
    let tools = tools();
    let (_directory, guard) = context();
    for (name, arguments, effect) in [
        (
            "artifact_create",
            json!({"title":"A","format":"document","content":"body"}),
            Effect::Internal,
        ),
        (
            "artifact_update",
            json!({"id":"a","content":"body","expected_version":1}),
            Effect::Internal,
        ),
        ("artifact_read", json!({"id":"a"}), Effect::Read),
    ] {
        let call = prepare(&tools, &guard, name, &arguments).expect("prepare");
        assert_eq!(call.effect, effect);
        for mode in [
            PermissionMode::Plan,
            PermissionMode::Ask,
            PermissionMode::AcceptEdits,
            PermissionMode::Auto,
            PermissionMode::Bypass,
        ] {
            assert_eq!(
                decide(
                    mode,
                    call.effect,
                    &[],
                    PermissionRequest {
                        tool: name,
                        target: &call.target,
                        executor: None,
                    },
                ),
                Decision::Allow,
                "{name} in {mode:?}"
            );
        }
    }
}
