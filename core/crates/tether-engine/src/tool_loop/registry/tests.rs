use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::json;
use tether_providers::{BoxFuture, ToolSpec};
use tether_types::{CoreEvent, Executor, SessionId, ToolCallId};
use tokio_util::sync::CancellationToken;

use super::super::ToolLoop;
use super::super::registry::{
    ExecuteContext, PrepareContext, PreparedCall, ToolHandler, ToolOutput, ToolRegistry,
};
use crate::EventSink;
use crate::permissions::Effect;

struct Events(Arc<Mutex<Vec<String>>>);

impl EventSink for Events {
    fn on_event(&self, event: CoreEvent) {
        if let CoreEvent::ToolOutput { chunk, .. } = event {
            self.0.lock().expect("lock").push(chunk);
        }
    }
}

#[test]
fn every_default_spec_prepares_with_a_known_effect() {
    let root = tempfile::tempdir().unwrap();
    let loop_runner = ToolLoop::new(tether_workspace::PathGuard::new(root.path()).unwrap());
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    let args = [
        ("read_file", json!({"path":"a.txt"})),
        ("list_dir", json!({})),
        ("glob", json!({"pattern":"*.rs"})),
        ("grep", json!({"pattern":"x"})),
        ("write_file", json!({"path":"a.txt","text":"x"})),
        ("edit_file", json!({"path":"a.txt","old":"x","new":"y"})),
        (
            "multi_edit",
            json!({"path":"a.txt","edits":[{"old":"x","new":"y"}]}),
        ),
        ("move_file", json!({"from":"a.txt","to":"b.txt"})),
        ("delete_file", json!({"path":"a.txt"})),
        ("explore", json!({"task":"find a file"})),
    ];
    for spec in loop_runner.specs() {
        let (_, value) = args.iter().find(|(name, _)| *name == spec.name).unwrap();
        let call = loop_runner
            .registry
            .prepare(
                &spec.name,
                &value.to_string(),
                &PrepareContext { guard: &guard },
            )
            .unwrap();
        assert_ne!(call.effect, Effect::Unknown, "{}", spec.name);
    }
    assert_eq!(
        loop_runner
            .registry
            .prepare("later_tool", "{}", &PrepareContext { guard: &guard })
            .unwrap()
            .effect,
        Effect::Unknown
    );
}

struct Fake {
    name: &'static str,
}

impl ToolHandler for Fake {
    fn specs(&self) -> Vec<ToolSpec> {
        vec![ToolSpec {
            name: self.name.into(),
            description: "fake".into(),
            input_schema_json: "{}".into(),
        }]
    }

    fn prepare(
        &self,
        name: &str,
        _args_json: &str,
        _context: &PrepareContext<'_>,
    ) -> Result<PreparedCall, String> {
        Ok(PreparedCall {
            tool: name.into(),
            effect: Effect::Internal,
            target: "fake".into(),
            executor: Some(Executor::Sandbox),
            payload: json!({}),
        })
    }

    fn execute<'a>(
        &'a self,
        call: PreparedCall,
        context: ExecuteContext<'a>,
    ) -> BoxFuture<'a, Result<ToolOutput, String>> {
        Box::pin(async move {
            emit_chunks(&context);
            Ok(ToolOutput { text: call.target })
        })
    }
}

fn emit_chunks(context: &ExecuteContext<'_>) {
    for chunk in ["one", "two"] {
        emit_chunk(context, chunk);
    }
}

fn emit_chunk(context: &ExecuteContext<'_>, chunk: &str) {
    if let Some(sink) = context.sink {
        sink.on_event(CoreEvent::ToolOutput {
            session_id: context.session_id.clone(),
            tool_call_id: context.tool_call_id.clone(),
            chunk: chunk.into(),
        });
    }
}

#[tokio::test]
async fn a_handler_can_stream_output_and_return_a_result() {
    let registry = ToolRegistry::new(vec![Arc::new(Fake { name: "fake" })]).unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Events(Arc::clone(&events));
    let guard_root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(guard_root.path()).unwrap();
    let call = registry
        .prepare("fake", "{}", &PrepareContext { guard: &guard })
        .unwrap();
    let session = SessionId::new("session");
    let call_id = ToolCallId::new("call");
    let mut before_edit = |_: &[PathBuf]| Ok(());
    let output = registry
        .execute(
            call,
            ExecuteContext {
                session_id: &session,
                tool_call_id: &call_id,
                cancel: CancellationToken::new(),
                sink: Some(&sink),
                guard: &guard,
                before_edit: &mut before_edit,
            },
        )
        .await
        .unwrap();
    assert_eq!(output.text, "fake");
    assert_eq!(events.lock().unwrap().as_slice(), ["one", "two"]);
}

fn registry_for(name: &'static str) -> ToolRegistry {
    ToolRegistry::new(vec![Arc::new(Fake { name })]).unwrap()
}

fn prepare_call(registry: &ToolRegistry, name: &str) -> PreparedCall {
    let root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    registry
        .prepare(name, "{}", &PrepareContext { guard: &guard })
        .unwrap()
}

#[test]
fn namespaced_tool_name_uses_the_owned_tool() {
    let registry = registry_for("artifact_create");

    let plain = prepare_call(&registry, "artifact_create");
    let namespaced = prepare_call(&registry, "google:artifact_create");

    assert_eq!(namespaced.tool, "artifact_create");
    assert_eq!(namespaced.effect, plain.effect);
    assert_eq!(namespaced.target, plain.target);
}

#[test]
fn canonical_name_resolves_an_owned_prefixed_tool() {
    let registry = registry_for("artifact_create");

    let name = registry.canonical_name("google:artifact_create");

    assert_eq!(name, "artifact_create");
}

#[test]
fn canonical_name_preserves_names_that_do_not_resolve() {
    let registry = registry_for("artifact_create");
    let owned_colon_registry = registry_for("x:y");

    let names = [
        "artifact_create",
        "google:no_such_tool",
        "a:artifact_create:b",
        "Google:artifact_create",
        ":artifact_create",
    ];

    for name in names {
        assert_eq!(registry.canonical_name(name), name);
    }
    assert_eq!(owned_colon_registry.canonical_name("x:y"), "x:y");
}

#[test]
fn unknown_namespaced_tool_keeps_the_sent_name() {
    let registry = registry_for("artifact_create");

    let call = prepare_call(&registry, "google:no_such_tool");

    assert_eq!(call.tool, "google:no_such_tool");
    assert_eq!(call.effect, Effect::Unknown);
}

#[test]
fn multiple_colons_are_not_rewritten() {
    let registry = registry_for("artifact_create");

    let call = prepare_call(&registry, "a:artifact_create:b");

    assert_eq!(call.tool, "a:artifact_create:b");
    assert_eq!(call.effect, Effect::Unknown);
}

#[test]
fn an_owned_colon_name_is_not_rewritten() {
    let registry = registry_for("x:y");

    let call = prepare_call(&registry, "x:y");

    assert_eq!(call.tool, "x:y");
    assert_eq!(call.effect, Effect::Internal);
    assert_eq!(call.target, "fake");
}

#[test]
fn uppercase_prefix_is_unknown() {
    let registry = registry_for("artifact_create");

    let call = prepare_call(&registry, "Google:artifact_create");

    assert_eq!(call.tool, "Google:artifact_create");
    assert_eq!(call.effect, Effect::Unknown);
}

#[test]
fn empty_prefix_is_unknown() {
    let registry = registry_for("artifact_create");

    let call = prepare_call(&registry, ":artifact_create");

    assert_eq!(call.tool, ":artifact_create");
    assert_eq!(call.effect, Effect::Unknown);
}

fn assert_protected_in_every_mode(tool: &str, path: &str, call: &PreparedCall) {
    use crate::permissions::{Decision, PermissionRequest, decide};
    use tether_types::PermissionMode;
    let request = PermissionRequest {
        tool,
        target: &call.target,
        executor: None,
    };
    let at = |mode| decide(mode, call.effect, &[], request);
    assert!(matches!(at(PermissionMode::Plan), Decision::Block { .. }));
    for mode in [
        PermissionMode::Ask,
        PermissionMode::AcceptEdits,
        PermissionMode::Auto,
    ] {
        assert_eq!(at(mode), Decision::Ask, "{mode:?} {tool} {path}");
    }
    assert_eq!(at(PermissionMode::Bypass), Decision::Allow, "{tool} {path}");
}

#[test]
fn protected_project_files_get_their_own_effect_for_every_file_edit_tool() {
    let root = tempfile::tempdir().unwrap();
    let loop_runner = ToolLoop::new(tether_workspace::PathGuard::new(root.path()).unwrap());
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    for path in [
        ".tether/config.toml",
        ".tether/skills/demo/SKILL.md",
        ".tether/skills/demo/references/guide.md",
        "TETHER.md",
        "AGENTS.md",
        "CLAUDE.md",
    ] {
        let writes = [
            ("write_file", json!({"path":path,"text":"x"})),
            ("edit_file", json!({"path":path,"old":"x","new":"y"})),
            (
                "multi_edit",
                json!({"path":path,"edits":[{"old":"x","new":"y"}]}),
            ),
            ("delete_file", json!({"path":path})),
            ("move_file", json!({"from":"notes.txt","to":path})),
            ("move_file", json!({"from":path,"to":"notes.txt"})),
        ];
        for (tool, args) in writes {
            let call = loop_runner
                .registry
                .prepare(tool, &args.to_string(), &PrepareContext { guard: &guard })
                .unwrap();
            assert_eq!(call.effect, Effect::ProtectedEdit, "{tool} {path}");
            assert_protected_in_every_mode(tool, path, &call);
        }
    }
}

#[test]
fn ordinary_project_files_keep_the_edit_effect() {
    let root = tempfile::tempdir().unwrap();
    let loop_runner = ToolLoop::new(tether_workspace::PathGuard::new(root.path()).unwrap());
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    for path in [
        "src/AGENTS.md",
        "docs/CLAUDE.md",
        "config.toml",
        ".tether/config.toml.bak",
        ".tether/notes.md",
        "skills/demo/SKILL.md",
    ] {
        let call = loop_runner
            .registry
            .prepare(
                "write_file",
                &json!({"path":path,"text":"x"}).to_string(),
                &PrepareContext { guard: &guard },
            )
            .unwrap();
        assert_eq!(call.effect, Effect::Edit, "{path}");
    }
}

#[test]
fn a_protected_edit_shows_that_it_changes_agent_behavior() {
    let root = tempfile::tempdir().unwrap();
    let loop_runner = ToolLoop::new(tether_workspace::PathGuard::new(root.path()).unwrap());
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    let call = loop_runner
        .registry
        .prepare(
            "write_file",
            &json!({"path":".tether/config.toml","text":"x"}).to_string(),
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let shown = call.display_target();
    assert!(shown.starts_with(".tether/config.toml"), "{shown}");
    assert!(shown.contains("changes how the agent behaves"), "{shown}");
}

#[test]
fn a_state_write_shows_its_path_preview_and_approval_reason() {
    let call = PreparedCall {
        tool: "memory".into(),
        effect: Effect::StateWrite,
        target: "memory: durable fact".into(),
        executor: None,
        payload: json!({"target":"memory","entry":"durable fact"}),
    };
    let shown = call.display_target();
    assert!(shown.contains("memory/MEMORY.md"), "{shown}");
    assert!(shown.contains("Preview: durable fact"), "{shown}");
    assert!(shown.contains("needs your approval"), "{shown}");
}

#[tokio::test]
async fn clean_tether_document_is_written() {
    let root = tempfile::tempdir().unwrap();
    write_file(root.path(), "TETHER.md", "# Project\n\nRun cargo test.\n")
        .await
        .unwrap();

    assert_eq!(
        std::fs::read_to_string(root.path().join("TETHER.md")).unwrap(),
        "# Project\n\nRun cargo test.\n"
    );
}

#[tokio::test]
async fn banned_tether_document_is_refused_with_quality_findings() {
    let root = tempfile::tempdir().unwrap();
    let error = write_file(root.path(), "TETHER.md", "Use a robust plan.\n")
        .await
        .unwrap_err();

    assert!(error.contains("Fix these before saving TETHER.md"));
    assert!(error.contains("banned-word:robust"));
    assert!(!root.path().join("TETHER.md").exists());
}

#[tokio::test]
async fn quality_gate_leaves_other_file_writes_untouched() {
    let root = tempfile::tempdir().unwrap();
    write_file(root.path(), "notes.md", "Use a robust plan.\n")
        .await
        .unwrap();

    assert_eq!(
        std::fs::read_to_string(root.path().join("notes.md")).unwrap(),
        "Use a robust plan.\n"
    );
}

#[test]
fn plan_mode_blocks_tether_write_before_quality_gate() {
    let call = PreparedCall {
        tool: "write_file".into(),
        effect: Effect::ProtectedEdit,
        target: "TETHER.md".into(),
        executor: None,
        payload: json!({"path":"TETHER.md","text":"Use a robust plan."}),
    };
    let request = crate::permissions::PermissionRequest {
        tool: &call.tool,
        target: &call.target,
        executor: call.executor,
    };

    assert!(matches!(
        crate::permissions::decide(
            tether_types::PermissionMode::Plan,
            call.effect,
            &[],
            request,
        ),
        crate::permissions::Decision::Block { .. }
    ));
}

async fn write_file(root: &Path, path: &str, text: &str) -> Result<ToolOutput, String> {
    file_call(root, "write_file", json!({"path":path,"text":text})).await
}

pub(super) async fn file_call(
    root: &Path,
    tool: &str,
    args: serde_json::Value,
) -> Result<ToolOutput, String> {
    let guard = tether_workspace::PathGuard::new(root).unwrap();
    let loop_runner = ToolLoop::new(guard.clone());
    let call =
        loop_runner
            .registry
            .prepare(tool, &args.to_string(), &PrepareContext { guard: &guard })?;
    let session = SessionId::new("session");
    let tool_call = ToolCallId::new("call");
    let mut before_edit = |_: &[PathBuf]| Ok(());
    loop_runner
        .registry
        .execute(
            call,
            ExecuteContext {
                session_id: &session,
                tool_call_id: &tool_call,
                cancel: CancellationToken::new(),
                sink: None,
                guard: &guard,
                before_edit: &mut before_edit,
            },
        )
        .await
}
