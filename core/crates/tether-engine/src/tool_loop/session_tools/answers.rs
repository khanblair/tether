//! Formats the person's answers to `ask_user` as the tool result text.

use tether_types::QuestionItem;

use crate::{Answer, QuestionAnswer};

/// Total answer text budget. The tool loop result cap is 16 KiB, so this leaves room for block separators.
const ANSWER_TEXT_BUDGET: usize = 16_000;
const ANSWER_CUT_MARKER: &str = "[cut]";

/// Renders every answer, or the cancelled text, for the model.
pub(super) fn answer_text(answer: Answer, questions: &[QuestionItem]) -> String {
    match answer {
        Answer::Cancelled => "The user did not answer".to_owned(),
        Answer::Answers(answers) => {
            let block_budget = ANSWER_TEXT_BUDGET / questions.len().max(1);
            questions
                .iter()
                .enumerate()
                .map(|(index, question)| {
                    truncate_answer_block(
                        &answer_block(index, question, answers.get(index)),
                        block_budget,
                    )
                })
                .collect::<Vec<_>>()
                .join("\n\n")
        }
    }
}

fn truncate_answer_block(text: &str, budget: usize) -> String {
    if text.chars().count() <= budget {
        return text.to_owned();
    }
    let content_budget = budget.saturating_sub(ANSWER_CUT_MARKER.chars().count());
    let mut output: String = text.chars().take(content_budget).collect();
    output.push_str(ANSWER_CUT_MARKER);
    output
}

fn answer_block(index: usize, question: &QuestionItem, answer: Option<&QuestionAnswer>) -> String {
    let Some(answer) = answer else {
        return format!("Question {}: skipped, decide for me", index + 1);
    };
    let heading = question
        .header
        .clone()
        .unwrap_or_else(|| format!("Question {}", index + 1));
    let kind = if question.multi_select {
        "multiple choice"
    } else {
        "single choice"
    };
    let mut choices = answer.choices.clone();
    let text_choice = answer
        .text
        .as_deref()
        .filter(|text| question.options.iter().any(|option| option.label == *text));
    if let Some(choice) = text_choice
        && !choices.iter().any(|selected| selected == choice)
    {
        choices.push(choice.to_owned());
    }
    let result = if answer.skipped {
        "skipped, decide for me".to_owned()
    } else if choices.is_empty() {
        answer.text.as_deref().map_or_else(
            || "skipped, decide for me".to_owned(),
            |text| format!("answered: {text}"),
        )
    } else {
        let chosen = choices
            .iter()
            .map(|choice| format!("\"{choice}\""))
            .collect::<Vec<_>>()
            .join(", ");
        match answer
            .text
            .as_deref()
            .filter(|text| Some(*text) != text_choice)
        {
            Some(text) => format!("chose {chosen} and answered: {text}"),
            None => format!("chose {chosen}"),
        }
    };
    if question.header.is_some() {
        format!("{heading} ({kind}): {result}")
    } else {
        format!("{}\n{heading} ({kind}): {result}", question.question)
    }
}
