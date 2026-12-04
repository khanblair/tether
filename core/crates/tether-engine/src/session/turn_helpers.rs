use std::collections::HashSet;

use tether_types::{MessagePart, Role};

use crate::commands::{MentionResolution, context_block};

pub(super) fn append_environment_notice(
    messages: &mut [tether_types::Message],
    notice: Option<&str>,
) {
    let Some(notice) = notice else {
        return;
    };
    let Some(message) = messages.last_mut() else {
        return;
    };
    if message.role != Role::User {
        return;
    }
    message.parts.push(MessagePart::Text {
        text: format!("\n\n{notice}"),
    });
}

pub(super) fn agent_created_skill_names(messages: &[tether_types::Message]) -> HashSet<String> {
    messages
        .iter()
        .flat_map(|message| message.parts.iter())
        .filter_map(|part| match part {
            MessagePart::ToolResult {
                is_error: false,
                text,
                ..
            } => text
                .strip_prefix("skill create completed: ")
                .map(str::to_owned),
            _ => None,
        })
        .collect()
}

pub(super) fn skill_name(line: &str) -> Option<String> {
    let text = line.strip_prefix("- ")?;
    let name = text.split_once(':').map_or(text, |(name, _)| name).trim();
    (!name.is_empty()).then(|| name.to_owned())
}

pub(super) fn append_mention_context(
    messages: &mut [tether_types::Message],
    mentions: &MentionResolution,
) {
    if mentions.attached.is_empty() {
        return;
    }
    let context = context_block(&mentions.attached);
    if let Some(message) = messages
        .iter_mut()
        .rev()
        .find(|message| message.role == Role::User)
        && let Some(MessagePart::Text { text }) = message
            .parts
            .iter_mut()
            .find(|part| matches!(part, MessagePart::Text { .. }))
    {
        text.push_str("\n\n");
        text.push_str(&context);
    }
}
