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
fn state_writes_persist_so_plan_blocks_them_and_other_modes_allow_them() {
    for (mode, expected) in [
        (
            PermissionMode::Plan,
            Decision::Block {
                reason: "Plan mode blocks memory, vault, and skill writes because they persist after the session".into(),
            },
        ),
        (PermissionMode::Ask, Decision::Allow),
        (PermissionMode::AcceptEdits, Decision::Allow),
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
