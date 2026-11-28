//! Pending question values exposed to the platform.

use tether_types::{QuestionItem, QuestionOption};

/// One answer option exposed to the platform.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct QuestionOptionView {
    /// The label shown in the choice row.
    pub label: String,
    /// Optional supporting text shown below the label.
    pub description: Option<String>,
}

impl From<QuestionOption> for QuestionOptionView {
    fn from(option: QuestionOption) -> Self {
        Self {
            label: option.label,
            description: option.description,
        }
    }
}

/// One structured question exposed to the platform.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct QuestionView {
    /// Optional short heading shown as a chip.
    pub header: Option<String>,
    /// The question text.
    pub question: String,
    /// Whether more than one option may be chosen.
    pub multi_select: bool,
    /// The available answer options.
    pub options: Vec<QuestionOptionView>,
    /// Whether the user may enter a custom answer.
    pub allow_other: bool,
}

impl From<QuestionItem> for QuestionView {
    fn from(question: QuestionItem) -> Self {
        Self {
            header: question.header,
            question: question.question,
            multi_select: question.multi_select,
            options: question.options.into_iter().map(Into::into).collect(),
            allow_other: question.allow_other,
        }
    }
}

/// One answer returned for a structured question.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct QuestionAnswerView {
    /// Labels selected from the available options.
    pub choices: Vec<String>,
    /// Text entered through the Other field.
    pub text: Option<String>,
    /// Whether the user asked the agent to decide.
    pub skipped: bool,
}

/// A question waiting for an answer from the platform.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PendingQuestionView {
    /// The provider call waiting for an answer.
    pub tool_call_id: String,
    /// Question text.
    pub question: String,
    /// Tappable answer options.
    pub options: Vec<String>,
    /// Whether typed answers are accepted.
    pub allow_free_text: bool,
    /// The structured questions in this request.
    pub questions: Vec<QuestionView>,
}
