//! User-facing question resolution for session actors.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tether_engine::{Answer, Asker, BoxFuture, QuestionAnswer, QuestionRequest};
use tether_types::{SessionId, ToolCallId};
use tokio::sync::oneshot;

use crate::views::{PendingQuestionView, QuestionAnswerView, QuestionView};
use crate::{SessionRuntime, SessionRuntimeError};

struct PendingQuestion {
    request: QuestionRequest,
    answer: oneshot::Sender<Answer>,
}

/// Coordinates question requests between an actor and the app.
pub(crate) struct QuestionBroker {
    interactive: AtomicBool,
    pending: Mutex<HashMap<ToolCallId, PendingQuestion>>,
}

impl QuestionBroker {
    pub(crate) fn new() -> Self {
        Self {
            interactive: AtomicBool::new(false),
            pending: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn set_interactive(&self, enabled: bool) {
        self.interactive.store(enabled, Ordering::Release);
    }

    fn answer(
        &self,
        session_id: &SessionId,
        tool_call_id: &ToolCallId,
        answer: String,
    ) -> Result<(), SessionRuntimeError> {
        let mut pending = self
            .pending
            .lock()
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let belongs = pending
            .get(tool_call_id)
            .is_some_and(|question| question.request.session_id == *session_id);
        if !belongs {
            return Err(SessionRuntimeError::NotFound);
        }
        let answer_value = QuestionAnswer {
            choices: Vec::new(),
            text: Some(answer),
            skipped: false,
        };
        let pending_question = pending
            .get(tool_call_id)
            .ok_or(SessionRuntimeError::NotFound)?;
        validate_answers(
            &pending_question.request.questions,
            std::slice::from_ref(&answer_value),
        )?;
        let question = pending
            .remove(tool_call_id)
            .ok_or(SessionRuntimeError::NotFound)?;
        drop(question.answer.send(Answer::Answers(vec![answer_value])));
        Ok(())
    }

    fn answer_questions(
        &self,
        session_id: &SessionId,
        tool_call_id: &ToolCallId,
        answers: Vec<QuestionAnswer>,
    ) -> Result<(), SessionRuntimeError> {
        let mut pending = self
            .pending
            .lock()
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let question = pending
            .get(tool_call_id)
            .filter(|question| question.request.session_id == *session_id)
            .ok_or(SessionRuntimeError::NotFound)?;
        validate_answers(&question.request.questions, &answers)?;
        let question = pending
            .remove(tool_call_id)
            .ok_or(SessionRuntimeError::NotFound)?;
        drop(question.answer.send(Answer::Answers(answers)));
        Ok(())
    }

    fn pending_for(
        &self,
        session_id: &SessionId,
    ) -> Result<Vec<PendingQuestionView>, SessionRuntimeError> {
        let pending = self
            .pending
            .lock()
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let mut questions: Vec<_> = pending
            .values()
            .filter(|question| question.request.session_id == *session_id)
            .map(|question| PendingQuestionView {
                tool_call_id: question.request.tool_call_id.to_string(),
                question: question
                    .request
                    .questions
                    .first()
                    .map_or_else(String::new, |item| item.question.clone()),
                options: question
                    .request
                    .questions
                    .first()
                    .map_or_else(Vec::new, |item| {
                        item.options
                            .iter()
                            .map(|option| option.label.clone())
                            .collect()
                    }),
                allow_free_text: question
                    .request
                    .questions
                    .first()
                    .is_some_and(|item| item.allow_other),
                questions: question
                    .request
                    .questions
                    .clone()
                    .into_iter()
                    .map(QuestionView::from)
                    .collect(),
            })
            .collect();
        questions.sort_by(|left, right| left.tool_call_id.cmp(&right.tool_call_id));
        Ok(questions)
    }

    fn remove(&self, tool_call_id: &ToolCallId) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove(tool_call_id);
        }
    }
}

impl Asker for QuestionBroker {
    fn interactive(&self) -> bool {
        self.interactive.load(Ordering::Acquire)
    }

    fn ask(
        &self,
        request: QuestionRequest,
        cancel: tokio_util::sync::CancellationToken,
    ) -> BoxFuture<'_, Answer> {
        let (sender, receiver) = oneshot::channel();
        let inserted = self
            .pending
            .lock()
            .map(|mut pending| {
                pending.insert(
                    request.tool_call_id.clone(),
                    PendingQuestion {
                        request: request.clone(),
                        answer: sender,
                    },
                );
            })
            .is_ok();
        if !inserted {
            return Box::pin(std::future::ready(Answer::Cancelled));
        }
        let tool_call_id = request.tool_call_id;
        Box::pin(async move {
            tokio::select! {
                answer = receiver => answer.unwrap_or(Answer::Cancelled),
                () = cancel.cancelled() => {
                    self.remove(&tool_call_id);
                    Answer::Cancelled
                }
            }
        })
    }
}

#[uniffi::export]
impl SessionRuntime {
    /// Answers a pending question.
    ///
    /// # Errors
    /// Returns `NotFound` when the question is unknown, answered, or belongs to another session.
    pub fn answer_question(
        &self,
        session_id: &str,
        tool_call_id: &str,
        answer: String,
    ) -> Result<(), SessionRuntimeError> {
        self.broker.questions().answer(
            &SessionId::new(session_id),
            &ToolCallId::new(tool_call_id),
            answer,
        )
    }

    /// Answers all questions in one pending form.
    ///
    /// # Errors
    /// Returns an error when the answer does not match the pending questions.
    pub fn answer_questions(
        &self,
        session_id: &str,
        tool_call_id: &str,
        answers: Vec<QuestionAnswerView>,
    ) -> Result<(), SessionRuntimeError> {
        self.broker.questions().answer_questions(
            &SessionId::new(session_id),
            &ToolCallId::new(tool_call_id),
            answers
                .into_iter()
                .map(|answer| QuestionAnswer {
                    choices: answer.choices,
                    text: answer.text,
                    skipped: answer.skipped,
                })
                .collect(),
        )
    }

    /// Lists questions currently waiting for a session answer.
    ///
    /// # Errors
    /// Returns `Unavailable` when the broker lock is poisoned.
    pub fn pending_questions(
        &self,
        session_id: &str,
    ) -> Result<Vec<PendingQuestionView>, SessionRuntimeError> {
        self.broker
            .questions()
            .pending_for(&SessionId::new(session_id))
    }
}

fn validate_answers(
    questions: &[tether_engine::QuestionItem],
    answers: &[QuestionAnswer],
) -> Result<(), SessionRuntimeError> {
    if questions.len() != answers.len() {
        return Err(SessionRuntimeError::EmptyInput);
    }
    for (question, answer) in questions.iter().zip(answers) {
        if answer.skipped && (!answer.choices.is_empty() || answer.text.is_some()) {
            return Err(SessionRuntimeError::EmptyInput);
        }
        if !question.multi_select && answer.choices.len() > 1 {
            return Err(SessionRuntimeError::EmptyInput);
        }
        if answer.choices.iter().any(|choice| {
            !question
                .options
                .iter()
                .any(|option| option.label == *choice)
        }) {
            return Err(SessionRuntimeError::EmptyInput);
        }
        let text_is_choice = answer
            .text
            .as_ref()
            .is_some_and(|text| question.options.iter().any(|option| option.label == *text));
        if answer
            .text
            .as_ref()
            .is_some_and(|text| text.chars().count() > 4_000)
        {
            return Err(SessionRuntimeError::EmptyInput);
        }
        if answer.text.is_some() && !question.allow_other && !text_is_choice {
            return Err(SessionRuntimeError::EmptyInput);
        }
        let has_nonblank_text = answer
            .text
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty());
        if !answer.skipped && answer.choices.is_empty() && !has_nonblank_text {
            return Err(SessionRuntimeError::EmptyInput);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "questions_tests.rs"]
mod tests;
