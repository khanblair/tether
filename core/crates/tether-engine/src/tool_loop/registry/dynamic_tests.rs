use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::json;
use tether_providers::{BoxFuture, ToolSpec};
use tether_types::{Executor, SessionId, ToolCallId};
use tokio_util::sync::CancellationToken;

use super::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler, ToolOutput, ToolRegistry};
use crate::permissions::Effect;

struct DynamicHandler {
    ready: Arc<AtomicBool>,
}

impl ToolHandler for DynamicHandler {
    fn specs(&self) -> Vec<ToolSpec> {
        self.ready
            .load(Ordering::Relaxed)
            .then(|| tool_spec("late_tool"))
            .into_iter()
            .collect()
    }

    fn serves(&self, name: &str) -> bool {
        (name == "late_tool" && self.ready.load(Ordering::Relaxed)) || name == "owned_tool"
    }

    fn prepare(
        &self,
        name: &str,
        _args_json: &str,
        _context: &PrepareContext<'_>,
    ) -> Result<PreparedCall, String> {
        Ok(prepared(name, "dynamic"))
    }

    fn execute<'a>(
        &'a self,
        call: PreparedCall,
        _context: ExecuteContext<'a>,
    ) -> BoxFuture<'a, Result<ToolOutput, String>> {
        Box::pin(async move { Ok(ToolOutput { text: call.target }) })
    }

    fn blocks_in_plan(&self, _call: &PreparedCall) -> bool {
        true
    }

    fn auto_approves(&self, _call: &PreparedCall) -> bool {
        true
    }

    fn result_limit(&self, _tool: &str) -> Option<usize> {
        Some(17)
    }
}

struct OwnerHandler;

impl ToolHandler for OwnerHandler {
    fn specs(&self) -> Vec<ToolSpec> {
        vec![tool_spec("owned_tool")]
    }

    fn prepare(
        &self,
        name: &str,
        _args_json: &str,
        _context: &PrepareContext<'_>,
    ) -> Result<PreparedCall, String> {
        Ok(prepared(name, "owner"))
    }

    fn execute<'a>(
        &'a self,
        call: PreparedCall,
        _context: ExecuteContext<'a>,
    ) -> BoxFuture<'a, Result<ToolOutput, String>> {
        Box::pin(async move { Ok(ToolOutput { text: call.target }) })
    }
}

fn tool_spec(name: &str) -> ToolSpec {
    ToolSpec {
        name: name.into(),
        description: "fake".into(),
        input_schema_json: "{}".into(),
    }
}

fn prepared(name: &str, target: &str) -> PreparedCall {
    PreparedCall {
        tool: name.into(),
        effect: Effect::Internal,
        target: target.into(),
        executor: Some(Executor::Sandbox),
        payload: json!({}),
    }
}

fn registry_fixture() -> (ToolRegistry, Arc<AtomicBool>) {
    let ready = Arc::new(AtomicBool::new(false));
    let dynamic = Arc::new(DynamicHandler {
        ready: Arc::clone(&ready),
    });
    let registry = ToolRegistry::new(vec![dynamic, Arc::new(OwnerHandler)]).unwrap();
    (registry, ready)
}

#[tokio::test]
async fn dynamic_handler_routes_after_its_tool_appears() {
    let (registry, ready) = registry_fixture();
    let root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    let unknown = registry
        .prepare("late_tool", "{}", &PrepareContext { guard: &guard })
        .unwrap();
    assert_eq!(unknown.effect, Effect::Unknown);

    ready.store(true, Ordering::Relaxed);
    let call = registry
        .prepare("late_tool", "{}", &PrepareContext { guard: &guard })
        .unwrap();
    assert_eq!(call.tool, "late_tool");
    assert!(registry.blocks_in_plan(&call));
    assert!(registry.auto_approves(&call));
    assert_eq!(registry.result_limit("late_tool"), Some(17));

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
                sink: None,
                guard: &guard,
                before_edit: &mut before_edit,
            },
        )
        .await
        .unwrap();
    assert_eq!(output.text, "dynamic");
}

#[test]
fn an_unserved_dynamic_name_stays_unknown() {
    let (registry, _) = registry_fixture();
    let root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    let call = registry
        .prepare("missing_tool", "{}", &PrepareContext { guard: &guard })
        .unwrap();
    assert_eq!(call.tool, "missing_tool");
    assert_eq!(call.effect, Effect::Unknown);
}

#[test]
fn an_existing_owner_wins_over_dynamic_serves() {
    let (registry, ready) = registry_fixture();
    ready.store(true, Ordering::Relaxed);
    let root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    let call = registry
        .prepare("owned_tool", "{}", &PrepareContext { guard: &guard })
        .unwrap();
    assert_eq!(call.target, "owner");
}
