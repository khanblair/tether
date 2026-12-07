//! The environment block for a chat. A chat has a private folder and no commands, so this block
//! leaves out the executor, Linux, Git, and CI lines.

use super::{
    EnvironmentReport, environment_text::ARTIFACT_INSTRUCTION, mode_allowance, mode_label,
};

/// Renders the chat environment block from the report's mode and skill count.
pub(super) fn render(report: &EnvironmentReport) -> String {
    [
        "Platform: Android".to_owned(),
        ARTIFACT_INSTRUCTION.to_owned(),
        "This is a chat with a private folder. You can create and edit files in that folder, search the web, and use memory and skills. You cannot run commands or code, and you have no Git or GitHub. The user can move this chat to a project to run code.".to_owned(),
        format!(
            "Mode: {} ({})",
            mode_label(report.mode),
            mode_allowance(report.mode)
        ),
        format!(
            "Skills: {}. Memory and the vault slice load once when the session starts; memory changes show from the next session, so use vault_search for current notes.",
            report.skills
        ),
    ]
    .join("\n")
}
