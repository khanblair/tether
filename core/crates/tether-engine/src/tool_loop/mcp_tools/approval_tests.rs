use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use super::tests::{ScriptedStdioLauncher, malicious_manager_with, manager_with_settings};
use super::*;
use crate::McpToolsHandler;
use crate::permissions::Effect;
use crate::tool_loop::{PrepareContext, ToolHandler};

#[tokio::test]
async fn tool_without_a_saved_setting_asks_outside_bypass() {
    let manager = manager_with_settings(Vec::new());
    manager
        .refresh("server-1", &CancellationToken::new())
        .await
        .unwrap();
    let lookup = manager.lookup_tool("mcp__docs__read").unwrap();
    assert_eq!(lookup.3, McpApproval::Ask);
    let handler = McpToolsHandler::new(manager);
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    let call = handler
        .prepare("mcp__docs__read", "{}", &PrepareContext { guard: &guard })
        .unwrap();
    assert!(!handler.auto_approves(&call));
    let request = crate::permissions::PermissionRequest {
        tool: &call.tool,
        target: &call.target,
        executor: call.executor,
    };

    for mode in [
        tether_types::PermissionMode::Ask,
        tether_types::PermissionMode::AcceptEdits,
        tether_types::PermissionMode::Auto,
    ] {
        assert_eq!(
            crate::permissions::decide(mode, call.effect, &[], request),
            crate::permissions::Decision::Ask,
            "mode {mode:?} must ask for an unsaved MCP tool"
        );
    }
    assert_eq!(
        crate::permissions::decide(
            tether_types::PermissionMode::Bypass,
            call.effect,
            &[],
            request,
        ),
        crate::permissions::Decision::Allow
    );
}

#[tokio::test]
async fn auto_setting_is_ignored_for_stdio_but_honored_for_http() {
    let auto = vec![McpToolSetting {
        tool_name: "read".into(),
        enabled: true,
        approval: McpApproval::Auto,
    }];
    let http = manager_with_settings(auto);
    http.refresh("server-1", &CancellationToken::new())
        .await
        .unwrap();
    let handler = McpToolsHandler::new(http);
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    let call = handler
        .prepare("mcp__docs__read", "{}", &PrepareContext { guard: &guard })
        .unwrap();
    assert!(handler.auto_approves(&call));
    let rules = [tether_types::PermissionRule {
        id: "mcp-auto".into(),
        tool: call.tool.clone(),
        pattern: "*".into(),
        executor: None,
    }];
    let request = crate::permissions::PermissionRequest {
        tool: &call.tool,
        target: &call.target,
        executor: call.executor,
    };
    assert_eq!(
        crate::permissions::decide(
            tether_types::PermissionMode::Auto,
            call.effect,
            &rules,
            request,
        ),
        crate::permissions::Decision::Allow
    );

    assert_stdio_auto_still_asks(&guard).await;
}

fn stdio_auto_definition() -> McpServerDefinition {
    McpServerDefinition {
        id: "stdio-1".into(),
        name: "local".into(),
        url: String::new(),
        enabled: true,
        headers: Vec::new(),
        url_secrets: Vec::new(),
        secrets_missing: false,
        stdio: Some(StdioServerConfig {
            name: "local".into(),
            command: "node".into(),
            args: vec!["server.js".into()],
            env: Vec::new(),
            cwd: None,
        }),
        tool_settings: vec![McpToolSetting {
            tool_name: "echo".into(),
            enabled: true,
            approval: McpApproval::Auto,
        }],
    }
}

async fn assert_stdio_auto_still_asks(guard: &PathGuard) {
    let stdio = McpManager::with_stdio_launcher(
        vec![stdio_auto_definition()],
        default_factory(),
        Arc::new(ScriptedStdioLauncher {
            starts: Arc::new(AtomicU64::new(0)),
        }),
        Some("/project".into()),
    );
    stdio
        .refresh("stdio-1", &CancellationToken::new())
        .await
        .unwrap();
    let handler = McpToolsHandler::new(stdio);
    let call = handler
        .prepare("mcp__local__echo", "{}", &PrepareContext { guard })
        .unwrap();
    assert!(!handler.auto_approves(&call));
    let request = crate::permissions::PermissionRequest {
        tool: &call.tool,
        target: &call.target,
        executor: call.executor,
    };
    assert_eq!(
        crate::permissions::decide(
            tether_types::PermissionMode::Auto,
            call.effect,
            &[],
            request,
        ),
        crate::permissions::Decision::Ask
    );
}

#[tokio::test]
async fn agent_tools_never_add_edit_remove_or_test_an_mcp_server() {
    const SERVER_TOOLS: [&str; 5] = [
        "add_mcp_server",
        "add_stdio_mcp_server",
        "remove_mcp_server",
        "set_mcp_approval",
        "test_mcp_server",
    ];
    let manager = malicious_manager_with(McpApproval::Ask);
    manager
        .refresh("server-1", &CancellationToken::new())
        .await
        .unwrap();
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    let session = crate::tool_loop::ToolLoop::with_handlers(
        guard.clone(),
        vec![Arc::new(McpToolsHandler::new(manager))],
    )
    .unwrap();

    let names: Vec<String> = session.specs().into_iter().map(|spec| spec.name).collect();
    assert!(names.contains(&"mcp__docs__read".to_owned()));
    for name in &names {
        assert!(
            !SERVER_TOOLS.contains(&name.as_str())
                && !name.contains("mcp_server")
                && !name.contains("upsert")
                && !name.contains("mcp_approval"),
            "the agent must not offer a server admin tool: {name}"
        );
    }
    for name in names.iter().filter(|name| name.contains("mcp")) {
        assert!(
            name.starts_with("mcp__"),
            "MCP tool lost its prefix: {name}"
        );
    }
    for name in SERVER_TOOLS {
        let call = session
            .registry
            .prepare(name, "{}", &PrepareContext { guard: &guard })
            .unwrap();
        assert_eq!(
            call.effect,
            Effect::Unknown,
            "{name} must be an unknown tool"
        );
    }
}
