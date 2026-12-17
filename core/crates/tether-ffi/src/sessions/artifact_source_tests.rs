use std::sync::Arc;

use super::StoreArtifactSource;
use crate::ArtifactRuntime;
use tether_artifacts::ArtifactStore;
use tether_engine::{
    ArtifactSource, ArtifactToolError, ArtifactTools, ExecuteContext, NewArtifact, PrepareContext,
    ToolHandler,
};
use tether_types::{SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

fn run_tool(
    tools: &ArtifactTools,
    call: tether_engine::PreparedCall,
    guard: &PathGuard,
) -> tether_engine::ToolOutput {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let session_id = SessionId::new("session");
    let tool_call_id = ToolCallId::new("call");
    let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
    runtime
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
        .expect("tool")
}

#[test]
fn tool_created_artifact_is_visible_to_a_second_runtime() {
    let directory = tempfile::tempdir().expect("tempdir");
    let artifact_root = directory.path().join("artifacts");
    let source = StoreArtifactSource::new(ArtifactStore::open(&artifact_root).expect("store"));
    let tools = ArtifactTools::new(Arc::new(source), "project".into(), "session".into());
    let workspace = tempfile::tempdir().expect("workspace");
    let guard = PathGuard::new(workspace.path()).expect("guard");
    let call = tools
        .prepare(
            "artifact_create",
            r#"{"title":"Notes","format":"document","content":"body"}"#,
            &PrepareContext { guard: &guard },
        )
        .expect("prepare");
    let output = run_tool(&tools, call, &guard);
    let id =
        serde_json::from_str::<serde_json::Value>(&output.text).expect("result")["artifact_id"]
            .as_str()
            .expect("id")
            .to_owned();

    let runtime = ArtifactRuntime::new(artifact_root.to_str().expect("path")).expect("runtime");
    let listed = runtime.list(None, Some("text".into())).expect("list");
    assert_eq!(listed.len(), 1);
    let view = runtime.get_text(id).expect("get");
    assert_eq!(view.source_session_id.as_deref(), Some("session"));
    assert_eq!(
        runtime.text_versions(view.id).expect("versions")[0].author,
        "agent"
    );
}

#[test]
fn store_source_round_trips_text_and_revision_conflicts() {
    let directory = tempfile::tempdir().expect("tempdir");
    let source = StoreArtifactSource::new(
        ArtifactStore::open(directory.path().join("artifacts")).expect("store"),
    );
    let created = source
        .create(NewArtifact {
            title: "Page".into(),
            format: "document".into(),
            language: None,
            text: "first".into(),
            project_id: "project".into(),
            session_id: "session".into(),
        })
        .expect("create");
    assert_eq!(created.version, 1);

    let read = source.read(&created.id).expect("read");
    assert_eq!(read.text, "first");
    assert_eq!(read.info.format, "document");

    let updated = source
        .update(&created.id, 1, "second", Some("edited"))
        .expect("update");
    assert_eq!(updated.version, 2);
    assert!(matches!(
        source.update(&created.id, 1, "stale", None),
        Err(ArtifactToolError::Conflict { current_version: 2 })
    ));
}

#[test]
fn store_source_preserves_code_language_and_rejects_large_body() {
    let directory = tempfile::tempdir().expect("tempdir");
    let source = Arc::new(StoreArtifactSource::new(
        ArtifactStore::open(directory.path()).expect("store"),
    ));
    let created = source
        .create(NewArtifact {
            title: "Code".into(),
            format: "code".into(),
            language: Some("rust".into()),
            text: "fn main() {}".into(),
            project_id: "project".into(),
            session_id: "session".into(),
        })
        .expect("create");
    assert_eq!(
        source.read(&created.id).expect("read").language.as_deref(),
        Some("rust")
    );

    let error = source
        .create(NewArtifact {
            title: "Large".into(),
            format: "document".into(),
            language: None,
            text: "a".repeat(5 * 1024 * 1024 + 1),
            project_id: "project".into(),
            session_id: "session".into(),
        })
        .expect_err("large body");
    assert_eq!(
        error,
        ArtifactToolError::Invalid(
            "The body is too large: 5242881 bytes, the limit is 5242880.".into()
        )
    );
}

#[test]
fn tool_created_slide_deck_keeps_its_format() {
    let directory = tempfile::tempdir().expect("tempdir");
    let artifact_root = directory.path().join("artifacts");
    let source = StoreArtifactSource::new(ArtifactStore::open(&artifact_root).expect("store"));
    let tools = ArtifactTools::new(Arc::new(source), "project".into(), "session".into());
    let workspace = tempfile::tempdir().expect("workspace");
    let guard = PathGuard::new(workspace.path()).expect("guard");
    let call = tools
        .prepare(
            "artifact_create",
            r##"{"title":"Deck","format":"slides","content":"# One\n\n---\n\n# Two"}"##,
            &PrepareContext { guard: &guard },
        )
        .expect("prepare");
    let output = run_tool(&tools, call, &guard);
    let result = serde_json::from_str::<serde_json::Value>(&output.text).expect("result");
    assert_eq!(result["format"], "slides");

    let runtime = ArtifactRuntime::new(artifact_root.to_str().expect("path")).expect("runtime");
    let id = result["artifact_id"].as_str().expect("id").to_owned();
    assert_eq!(
        runtime.get_text(id).expect("get").format,
        crate::ArtifactFormatView::Slides
    );
}
