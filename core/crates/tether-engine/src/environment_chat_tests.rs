use super::{CiState, EnvironmentReport, GitState, LinuxState};
use crate::prompt::{PromptBuilder, PromptInputs};
use tether_types::PermissionMode;

fn chat_report() -> EnvironmentReport {
    EnvironmentReport {
        project_name: "Chats".into(),
        workspace_open: true,
        sandbox_programs: vec!["node".into()],
        linux: LinuxState::Ready,
        ci: CiState::NotConfigured,
        linux_network: Some(true),
        git: GitState {
            repository: true,
            branch: Some("main".into()),
            remote: Some("acme/app".into()),
            github_user: Some("octocat".into()),
            identity_set: true,
        },
        mode: PermissionMode::Ask,
        skills: 2,
        profile: None,
        chat: true,
        moved_chat_folder: None,
    }
}

fn project_report() -> EnvironmentReport {
    EnvironmentReport {
        chat: false,
        project_name: "Demo".into(),
        ..chat_report()
    }
}

#[test]
fn chat_block_says_private_folder_and_no_commands() {
    let text = chat_report().render_block();
    assert!(text.contains("private folder"), "{text}");
    assert!(text.contains("cannot run commands or code"), "{text}");
    assert!(text.contains("no Git or GitHub"), "{text}");
    assert!(text.contains("move this chat to a project"), "{text}");
}

#[test]
fn artifact_instruction_blocks_copying_files_and_app_previews() {
    let instruction = super::environment_text::ARTIFACT_INSTRUCTION;
    assert!(instruction.contains("never copy them into an artifact"));
    assert!(instruction.contains("stand-in for a preview"));

    let chat_block = chat_report().render_block();
    assert!(chat_block.contains(instruction));
}

#[test]
fn chat_block_has_no_run_git_ci_or_linux_line() {
    let text = chat_report().render_block();
    for line in text.lines() {
        assert!(!line.starts_with("Run:"), "{line}");
        assert!(!line.starts_with("Git:"), "{line}");
        assert!(!line.starts_with("Network for Linux mode"), "{line}");
        assert!(!line.contains("CI"), "{line}");
        assert!(!line.contains("Linux mode"), "{line}");
        assert!(!line.contains("Project type"), "{line}");
    }
}

#[test]
fn chat_report_has_no_setup_issues() {
    let report = EnvironmentReport {
        linux: LinuxState::NotSetUp,
        git: GitState {
            repository: false,
            branch: None,
            remote: None,
            github_user: None,
            identity_set: false,
        },
        ..chat_report()
    };
    assert_eq!(report.issues().len(), 0);
}

#[test]
fn chat_system_prompt_says_it_cannot_run_commands() {
    let prompt = PromptBuilder::build(&PromptInputs {
        environment: chat_report(),
        mode: PermissionMode::Ask,
        tool_specs: &[],
        global_instructions: "",
        project_instructions: "",
        memory_block: "",
        vault_block: "",
        skills_index: None,
        today: "2026-12-07",
    });
    assert!(prompt.text.contains("cannot run commands or code"));
}

#[test]
fn project_block_keeps_the_run_and_git_lines() {
    let text = project_report().render_block();
    assert!(text.contains("\nRun: sandbox packs"), "{text}");
    assert!(text.contains("\nGit: "), "{text}");
}

#[test]
fn project_block_explains_files_from_a_moved_chat() {
    let mut report = project_report();
    report.moved_chat_folder = Some("from-chat-01j0abcd-2".into());

    assert!(report.render_block().contains(
        "This session started as a chat. Files made before the move are in the project folder \"from-chat-01j0abcd-2\", so read older paths in the conversation with that prefix."
    ));
    report.moved_chat_folder = None;
    assert!(!report.render_block().contains("started as a chat"));
}
