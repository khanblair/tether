use std::sync::Arc;

use tether_engine::{QuestionItem, QuestionOption};

use super::*;

fn request() -> QuestionRequest {
    QuestionRequest {
        session_id: SessionId::new("session"),
        tool_call_id: ToolCallId::new("call"),
        questions: vec![
            QuestionItem {
                header: Some("One".into()),
                question: "Choose one".into(),
                multi_select: false,
                options: vec![
                    QuestionOption {
                        label: "A".into(),
                        description: None,
                    },
                    QuestionOption {
                        label: "B".into(),
                        description: Some("Second".into()),
                    },
                ],
                allow_other: false,
            },
            QuestionItem {
                header: None,
                question: "Choose many".into(),
                multi_select: true,
                options: vec![
                    QuestionOption {
                        label: "C".into(),
                        description: None,
                    },
                    QuestionOption {
                        label: "D".into(),
                        description: None,
                    },
                ],
                allow_other: true,
            },
        ],
    }
}

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "one broker test covers each invalid answer and the pending-state guarantee"
)]
async fn structured_answers_validate_and_leave_bad_questions_pending() {
    let broker = Arc::new(QuestionBroker::new());
    let waiting = broker.ask(request(), tokio_util::sync::CancellationToken::new());
    let pending = broker.pending_for(&SessionId::new("session")).unwrap();
    assert_eq!(pending[0].questions.len(), 2);
    assert_eq!(pending[0].questions[1].options[1].label, "D");

    let answers = |first: Vec<String>, second: QuestionAnswer| {
        vec![
            QuestionAnswer {
                choices: first,
                text: None,
                skipped: false,
            },
            second,
        ]
    };
    assert!(
        broker
            .answer_questions(
                &SessionId::new("session"),
                &ToolCallId::new("call"),
                vec![QuestionAnswer {
                    choices: vec!["A".into()],
                    text: None,
                    skipped: false,
                }],
            )
            .is_err()
    );
    assert!(
        broker
            .answer_questions(
                &SessionId::new("session"),
                &ToolCallId::new("call"),
                answers(
                    vec!["unknown".into()],
                    QuestionAnswer {
                        choices: vec!["C".into()],
                        text: None,
                        skipped: false,
                    },
                ),
            )
            .is_err()
    );
    assert_eq!(
        broker
            .pending_for(&SessionId::new("session"))
            .unwrap()
            .len(),
        1
    );
    broker
        .answer_questions(
            &SessionId::new("session"),
            &ToolCallId::new("call"),
            answers(
                vec!["A".into()],
                QuestionAnswer {
                    choices: vec!["C".into(), "D".into()],
                    text: None,
                    skipped: false,
                },
            ),
        )
        .unwrap();
    assert!(matches!(
        waiting.await,
        Answer::Answers(answers) if answers.len() == 2
    ));
}

#[tokio::test]
async fn old_answer_question_maps_to_text_answer() {
    let broker = QuestionBroker::new();
    let request = QuestionRequest::single(
        SessionId::new("session"),
        ToolCallId::new("call"),
        "Choose".into(),
        vec!["A".into(), "B".into()],
        false,
    );
    let waiting = broker.ask(request, tokio_util::sync::CancellationToken::new());
    broker
        .answer(
            &SessionId::new("session"),
            &ToolCallId::new("call"),
            "A".into(),
        )
        .unwrap();
    assert!(matches!(
        waiting.await,
        Answer::Answers(answers) if answers[0].text.as_deref() == Some("A")
    ));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one table covers the single-choice, Other, and skip validation cases"
)]
fn answer_validation_rejects_invalid_single_choice_forms() {
    let questions = request().questions;
    let invalid = [
        vec![
            QuestionAnswer {
                choices: vec!["A".into(), "B".into()],
                text: None,
                skipped: false,
            },
            QuestionAnswer {
                choices: vec!["C".into()],
                text: None,
                skipped: false,
            },
        ],
        vec![
            QuestionAnswer {
                choices: vec!["A".into()],
                text: Some("custom".into()),
                skipped: false,
            },
            QuestionAnswer {
                choices: vec!["C".into()],
                text: None,
                skipped: false,
            },
        ],
        vec![
            QuestionAnswer {
                choices: vec!["A".into()],
                text: None,
                skipped: false,
            },
            QuestionAnswer {
                choices: vec!["C".into()],
                text: None,
                skipped: true,
            },
        ],
    ];
    for answers in invalid {
        assert!(validate_answers(&questions, &answers).is_err());
    }
    assert!(
        validate_answers(
            &questions,
            &[
                QuestionAnswer {
                    choices: vec!["A".into()],
                    text: None,
                    skipped: false,
                },
                QuestionAnswer {
                    choices: Vec::new(),
                    text: None,
                    skipped: true,
                },
            ],
        )
        .is_ok()
    );
}

#[test]
fn answer_validation_rejects_blank_other_text_without_a_choice() {
    let questions = [QuestionItem {
        header: None,
        question: "Explain".into(),
        multi_select: false,
        options: vec![QuestionOption {
            label: "A".into(),
            description: None,
        }],
        allow_other: true,
    }];
    for text in ["", "   ", "\n\t"] {
        let error = validate_answers(
            &questions,
            &[QuestionAnswer {
                choices: Vec::new(),
                text: Some(text.into()),
                skipped: false,
            }],
        )
        .unwrap_err();
        assert!(matches!(error, SessionRuntimeError::EmptyInput));
        assert_eq!(error.to_string(), "input must have text");
    }
    assert!(
        validate_answers(
            &questions,
            &[QuestionAnswer {
                choices: Vec::new(),
                text: None,
                skipped: true,
            }],
        )
        .is_ok()
    );
    assert!(
        validate_answers(
            &questions,
            &[QuestionAnswer {
                choices: vec!["A".into()],
                text: None,
                skipped: false,
            }],
        )
        .is_ok()
    );
}
