use super::*;
use tether_types::{PermissionMode, PermissionRule};

fn request<'a>(tool: &'a str, target: &'a str) -> PermissionRequest<'a> {
    PermissionRequest {
        tool,
        target,
        executor: None,
    }
}

#[test]
fn state_writes_ask_in_ask_and_accept_edits_modes() {
    for (mode, expected) in [
        (
            PermissionMode::Plan,
            Decision::Block {
                reason: "Plan mode blocks memory, vault, and skill writes because they persist after the session".into(),
            },
        ),
        (PermissionMode::Ask, Decision::Ask),
        (PermissionMode::AcceptEdits, Decision::Ask),
        (PermissionMode::Auto, Decision::Allow),
        (PermissionMode::Bypass, Decision::Allow),
    ] {
        assert_eq!(
            decide(mode, Effect::StateWrite, &[], request("memory", "memory: x")),
            expected,
            "{mode:?}"
        );
    }
}

#[test]
fn adding_an_mcp_server_blocks_only_in_plan() {
    let blocked = Decision::Block {
        reason: "Plan mode blocks adding an MCP server".into(),
    };
    for (mode, expected) in [
        (PermissionMode::Plan, blocked),
        (PermissionMode::Ask, Decision::Ask),
        (PermissionMode::AcceptEdits, Decision::Ask),
        (PermissionMode::Auto, Decision::Ask),
        (PermissionMode::Bypass, Decision::Ask),
    ] {
        assert_eq!(
            decide(
                mode,
                Effect::McpAdd,
                &[],
                request("mcp_add_server", "https://example.test")
            ),
            expected,
            "{mode:?}"
        );
    }
}

#[test]
fn rules_never_allow_adding_an_mcp_server() {
    for (effect, tool, target) in [
        (Effect::Network, "mcp_add_server", "https://example.test"),
        (Effect::RunHost, "mcp_add_server", "node server.js"),
    ] {
        let rule = PermissionRule {
            id: "matching".into(),
            tool: tool.into(),
            pattern: "*".into(),
            executor: None,
        };
        assert_eq!(
            decide(
                PermissionMode::Bypass,
                Effect::McpAdd,
                std::slice::from_ref(&rule),
                request(tool, target)
            ),
            Decision::Ask,
            "{effect:?} rule must not allow MCP add"
        );
    }
    assert_eq!(
        rule_for(
            Effect::McpAdd,
            "mcp_add_server",
            "https://example.test",
            None
        ),
        None
    );
}

#[test]
fn gated_state_writes_ask_in_every_mode_except_bypass() {
    let blocked = Decision::Block {
        reason: "Plan mode blocks memory, vault, and skill writes because they persist after the session".into(),
    };
    for (mode, expected) in [
        (PermissionMode::Plan, blocked),
        (PermissionMode::Ask, Decision::Ask),
        (PermissionMode::AcceptEdits, Decision::Ask),
        (PermissionMode::Auto, Decision::Ask),
        (PermissionMode::Bypass, Decision::Allow),
    ] {
        assert_eq!(
            decide(
                mode,
                Effect::StateWriteGated,
                &[],
                request("memory", "memory: x")
            ),
            expected,
            "{mode:?}"
        );
    }
}

#[test]
fn an_always_rule_never_relaxes_a_gated_state_write() {
    let rules = [PermissionRule {
        id: "r1".into(),
        tool: "memory".into(),
        pattern: "memory: x".into(),
        executor: None,
    }];
    assert_eq!(
        decide(
            PermissionMode::Auto,
            Effect::StateWriteGated,
            &rules,
            request("memory", "memory: x")
        ),
        Decision::Ask
    );
    assert_eq!(
        rule_for(Effect::StateWriteGated, "memory", "memory: x", None),
        None
    );
}

#[test]
fn protected_edits_are_asked_in_ask_auto_and_accept_edits_and_blocked_in_plan() {
    let blocked = Decision::Block {
        reason: "Plan mode blocks changes to protected project files because they change how the agent behaves".into(),
    };
    for (mode, expected) in [
        (PermissionMode::Plan, blocked),
        (PermissionMode::Ask, Decision::Ask),
        (PermissionMode::AcceptEdits, Decision::Ask),
        (PermissionMode::Auto, Decision::Ask),
        (PermissionMode::Bypass, Decision::Allow),
    ] {
        assert_eq!(
            decide(
                mode,
                Effect::ProtectedEdit,
                &[],
                request("write_file", ".tether/config.toml")
            ),
            expected,
            "{mode:?}"
        );
    }
}

#[test]
fn an_always_rule_never_relaxes_a_protected_edit() {
    let rules = [PermissionRule {
        id: "r1".into(),
        tool: "write_file".into(),
        pattern: ".tether/config.toml".into(),
        executor: None,
    }];
    assert_eq!(
        decide(
            PermissionMode::Auto,
            Effect::ProtectedEdit,
            &rules,
            request("write_file", ".tether/config.toml")
        ),
        Decision::Ask
    );
    assert_eq!(
        rule_for(
            Effect::ProtectedEdit,
            "write_file",
            ".tether/config.toml",
            None
        ),
        None
    );
}
