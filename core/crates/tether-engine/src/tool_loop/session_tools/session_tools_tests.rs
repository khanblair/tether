use std::sync::Arc;
use std::sync::Mutex;

use tether_store::{BlobStore, Store};
use tether_types::{
    CoreEvent, MessagePart, ModelRef, PermissionMode, Provider, QuestionItem, Role, SessionId,
};

use super::*;
use crate::EventSink;
use crate::{Answer, QuestionAnswer, QuestionOption};

struct NoopAsker;

impl Asker for NoopAsker {
    fn interactive(&self) -> bool {
        false
    }

    fn ask(
        &self,
        _request: QuestionRequest,
        _cancel: tokio_util::sync::CancellationToken,
    ) -> crate::BoxFuture<'_, Answer> {
        Box::pin(std::future::ready(Answer::Cancelled))
    }
}

struct FixedAsker {
    answer: Answer,
    interactive: bool,
}

impl Asker for FixedAsker {
    fn interactive(&self) -> bool {
        self.interactive
    }

    fn ask(
        &self,
        _request: QuestionRequest,
        _cancel: tokio_util::sync::CancellationToken,
    ) -> crate::BoxFuture<'_, Answer> {
        let answer = self.answer.clone();
        Box::pin(std::future::ready(answer))
    }
}

struct Events(Mutex<Vec<CoreEvent>>);

impl EventSink for Events {
    fn on_event(&self, event: CoreEvent) {
        self.0.lock().unwrap().push(event);
    }
}

fn handler() -> SessionTools {
    SessionTools::new(
        Arc::new(NoopAsker),
        Arc::new(std::sync::Mutex::new(
            tether_store::Store::open_in_memory().unwrap(),
        )),
    )
}

fn context(root: &std::path::Path) -> PrepareContext<'_> {
    PrepareContext {
        guard: Box::leak(Box::new(tether_workspace::PathGuard::new(root).unwrap())),
    }
}

fn session_store() -> (Arc<Mutex<Store>>, SessionId) {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Tools", 1).unwrap();
    let session = store
        .create_session(
            &project.id,
            &ModelRef {
                provider: Provider::OpenAi,
                model_id: "model".into(),
            },
            PermissionMode::Plan,
            1,
        )
        .unwrap();
    (Arc::new(Mutex::new(store)), session.id)
}

fn execute_context<'a>(
    session_id: &'a SessionId,
    tool_call_id: &'a tether_types::ToolCallId,
    sink: Option<&'a Events>,
    root: &'a tether_workspace::PathGuard,
    before_edit: &'a mut (dyn FnMut(&[std::path::PathBuf]) -> Result<(), String> + Send),
) -> ExecuteContext<'a> {
    ExecuteContext {
        session_id,
        tool_call_id,
        cancel: tokio_util::sync::CancellationToken::new(),
        sink: sink.map(|value| value as &dyn EventSink),
        guard: root,
        before_edit,
    }
}

#[test]
fn validates_todo_limits_and_unique_active_item() {
    let root = tempfile::tempdir().unwrap();
    let handler = handler();
    let context = context(root.path());
    let empty = handler.prepare("todo_write", r#"{"todos":[]}"#, &context);
    assert_eq!(empty.unwrap_err(), "todos must contain 1 to 30 items");
    let too_long = format!(
        r#"{{"todos":[{{"text":"{}","status":"pending"}}]}}"#,
        "a".repeat(201)
    );
    assert_eq!(
        handler
            .prepare("todo_write", &too_long, &context)
            .unwrap_err(),
        "todo text must contain 1 to 200 characters"
    );
    let two_active =
        r#"{"todos":[{"text":"a","status":"in_progress"},{"text":"b","status":"in_progress"}]}"#;
    assert_eq!(
        handler
            .prepare("todo_write", two_active, &context)
            .unwrap_err(),
        "todos may contain at most one in_progress item"
    );
    assert_eq!(
        handler
            .prepare(
                "todo_write",
                r#"{"todos":[{"text":"a","status":"pending"}],"extra":1}"#,
                &context
            )
            .unwrap_err(),
        "unknown tool argument: extra"
    );
}

#[test]
fn validates_question_defaults_and_types() {
    let root = tempfile::tempdir().unwrap();
    let handler = handler();
    let context = context(root.path());
    let prepared = handler
        .prepare("ask_user", r#"{"question":"Choose"}"#, &context)
        .unwrap();
    assert_eq!(prepared.target, "Choose");
    assert_eq!(prepared.payload["questions"][0]["allow_other"], true);
    assert_eq!(
        handler
            .prepare("ask_user", r#"{"question":12}"#, &context)
            .unwrap_err(),
        "question must be a string"
    );
    assert_eq!(
        handler
            .prepare("ask_user", r#"{"question":"q","options":[1]}"#, &context)
            .unwrap_err(),
        "each options item must be a string"
    );
}

#[test]
fn prepares_structured_questions_with_string_and_object_options() {
    let root = tempfile::tempdir().unwrap();
    let handler = handler();
    let context = context(root.path());
    let prepared = handler
        .prepare(
            "ask_user",
            r#"{"questions":[{"question":"One","options":["A","B"]},{"question":"Two","multi_select":true,"options":[{"label":"C","description":"Details"},{"label":"D"}]},{"question":"Three"}]}"#,
            &context,
        )
        .unwrap();
    assert_eq!(prepared.payload["questions"].as_array().unwrap().len(), 3);
    assert_eq!(prepared.payload["questions"][1]["multi_select"], true);
    assert_eq!(
        prepared.payload["questions"][1]["options"][0]["description"],
        "Details"
    );
}

#[test]
fn validates_structured_question_limits_and_duplicate_labels() {
    let root = tempfile::tempdir().unwrap();
    let handler = handler();
    let context = context(root.path());
    let five = r#"{"questions":[{"question":"1"},{"question":"2"},{"question":"3"},{"question":"4"},{"question":"5"}]}"#;
    let one_option = r#"{"questions":[{"question":"q","options":["A"],"allow_other":false}]}"#;
    let long_label = format!(
        r#"{{"questions":[{{"question":"q","options":[{{"label":"{}"}},{{"label":"B"}}]}}]}}"#,
        "a".repeat(61)
    );
    let long_description = format!(
        r#"{{"questions":[{{"question":"q","options":[{{"label":"A","description":"{}"}},{{"label":"B"}}]}}]}}"#,
        "a".repeat(141)
    );
    let long_header = format!(
        r#"{{"questions":[{{"header":"{}","question":"q"}}]}}"#,
        "a".repeat(13)
    );
    let duplicate = r#"{"questions":[{"question":"q","options":["A","A"]}]}"#;
    for (arguments, error) in [
        (five, "ask_user accepts 1 to 4 questions"),
        (
            one_option,
            "each question needs 2 to 4 options (or none with allow_other)",
        ),
        (
            long_label.as_str(),
            "an option label is at most 60 characters",
        ),
        (
            long_description.as_str(),
            "a description is at most 140 characters",
        ),
        (long_header.as_str(), "a header is at most 12 characters"),
        (
            duplicate,
            "option labels must be unique within each question",
        ),
    ] {
        assert_eq!(
            handler
                .prepare("ask_user", arguments, &context)
                .unwrap_err(),
            error
        );
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one assertion covers every structured answer rendering form"
)]
fn renders_all_structured_answer_forms_and_cancelled() {
    let questions = vec![
        QuestionItem {
            header: Some("Choice".into()),
            question: "Pick one".into(),
            multi_select: false,
            options: vec![
                QuestionOption {
                    label: "A".into(),
                    description: None,
                },
                QuestionOption {
                    label: "B".into(),
                    description: None,
                },
            ],
            allow_other: false,
        },
        QuestionItem {
            header: Some("Many".into()),
            question: "Pick many".into(),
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
            allow_other: false,
        },
        QuestionItem {
            header: None,
            question: "Explain".into(),
            multi_select: false,
            options: Vec::new(),
            allow_other: true,
        },
        QuestionItem {
            header: Some("Both".into()),
            question: "Choose and explain".into(),
            multi_select: false,
            options: vec![
                QuestionOption {
                    label: "E".into(),
                    description: None,
                },
                QuestionOption {
                    label: "F".into(),
                    description: None,
                },
            ],
            allow_other: true,
        },
        QuestionItem {
            header: Some("Skip".into()),
            question: "Skip this".into(),
            multi_select: false,
            options: Vec::new(),
            allow_other: true,
        },
    ];
    let output = answer_text(
        Answer::Answers(vec![
            QuestionAnswer {
                choices: vec!["A".into()],
                text: None,
                skipped: false,
            },
            QuestionAnswer {
                choices: vec!["C".into(), "D".into()],
                text: None,
                skipped: false,
            },
            QuestionAnswer {
                choices: Vec::new(),
                text: Some("because".into()),
                skipped: false,
            },
            QuestionAnswer {
                choices: vec!["E".into()],
                text: Some("with context".into()),
                skipped: false,
            },
            QuestionAnswer {
                choices: Vec::new(),
                text: None,
                skipped: true,
            },
        ]),
        &questions,
    );
    assert_eq!(
        output,
        "Choice (single choice): chose \"A\"\n\nMany (multiple choice): chose \"C\", \"D\"\n\nExplain\nQuestion 3 (single choice): answered: because\n\nBoth (single choice): chose \"E\" and answered: with context\n\nSkip (single choice): skipped, decide for me"
    );
    assert_eq!(
        answer_text(Answer::Cancelled, &questions),
        "The user did not answer"
    );
}

#[test]
fn answer_text_gives_each_question_an_equal_budget() {
    let questions = (1..=4)
        .map(|number| QuestionItem {
            header: Some(format!("Question {number}")),
            question: format!("Question {number}?"),
            multi_select: false,
            options: Vec::new(),
            allow_other: true,
        })
        .collect::<Vec<_>>();
    let output = answer_text(
        Answer::Answers(
            (0..4)
                .map(|_| QuestionAnswer {
                    choices: Vec::new(),
                    text: Some("x".repeat(4_000)),
                    skipped: false,
                })
                .collect(),
        ),
        &questions,
    );
    let blocks = output.split("\n\n").collect::<Vec<_>>();
    assert_eq!(blocks.len(), 4);
    for (number, block) in blocks.iter().enumerate() {
        assert!(block.starts_with(&format!("Question {}", number + 1)));
        assert!(block.ends_with("[cut]"));
    }
    assert!(blocks.iter().all(|block| block.chars().count() <= 4_000));
}

#[test]
fn answer_text_keeps_a_short_question_whole_when_other_answers_are_long() {
    let questions = (1..=4)
        .map(|number| QuestionItem {
            header: Some(format!("Question {number}")),
            question: format!("Question {number}?"),
            multi_select: false,
            options: Vec::new(),
            allow_other: true,
        })
        .collect::<Vec<_>>();
    let output = answer_text(
        Answer::Answers(vec![
            QuestionAnswer {
                choices: Vec::new(),
                text: Some("short".into()),
                skipped: false,
            },
            QuestionAnswer {
                choices: Vec::new(),
                text: Some("y".repeat(4_000)),
                skipped: false,
            },
            QuestionAnswer {
                choices: Vec::new(),
                text: Some("z".repeat(4_000)),
                skipped: false,
            },
            QuestionAnswer {
                choices: Vec::new(),
                text: Some("w".repeat(4_000)),
                skipped: false,
            },
        ]),
        &questions,
    );
    let blocks = output.split("\n\n").collect::<Vec<_>>();
    assert_eq!(blocks.len(), 4);
    assert_eq!(blocks[0], "Question 1 (single choice): answered: short");
    assert!(blocks[1].starts_with("Question 2"));
    assert!(blocks[2].starts_with("Question 3"));
    assert!(blocks[3].starts_with("Question 4"));
}

#[test]
fn validates_plan_paths_and_advertising() {
    let root = tempfile::tempdir().unwrap();
    let handler = handler();
    let context = context(root.path());
    let prepared = handler
        .prepare(
            "submit_plan",
            r#"{"summary":"s","steps":["a"],"files":["new.txt"]}"#,
            &context,
        )
        .unwrap();
    assert_eq!(prepared.target, "plan");
    assert_eq!(
        handler
            .prepare(
                "submit_plan",
                r#"{"summary":"s","steps":["a"],"files":["../escape"]}"#,
                &context
            )
            .unwrap_err(),
        "files must contain workspace-relative paths"
    );
    let plan_spec = SESSION_TOOL_SPECS
        .iter()
        .find(|spec| spec.name == "submit_plan")
        .unwrap();
    assert!(plan_spec.advertised_in(PermissionMode::Plan));
    assert!(!plan_spec.advertised_in(PermissionMode::Ask));
}

#[tokio::test]
async fn reads_only_a_session_owned_tool_result_on_a_character_boundary() {
    let root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    let (store, session_id) = session_store();
    let blob_root = root.path().join("blobs");
    let blobs = BlobStore::open(blob_root).unwrap();
    let full = "alpha🙂omega";
    let blob_id = blobs.put(full.as_bytes()).unwrap();
    store
        .lock()
        .unwrap()
        .append_message(
            &session_id,
            Role::Tool,
            &[MessagePart::ToolResult {
                tool_call_id: tether_types::ToolCallId::new("call"),
                is_error: false,
                text: "preview".into(),
                result_ref: Some(blob_id.clone()),
            }],
            1,
        )
        .unwrap();
    let handler = SessionTools::with_blobs(Arc::new(NoopAsker), store, blobs);
    let call = handler
        .prepare(
            "tool_result_read",
            &format!(r#"{{"blob_id":"{blob_id}","offset":5,"limit":4}}"#),
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let call_id = tether_types::ToolCallId::new("read");
    let mut before_edit = |_: &[std::path::PathBuf]| Ok(());
    let output = handler
        .execute(
            call,
            execute_context(&session_id, &call_id, None, &guard, &mut before_edit),
        )
        .await
        .unwrap();
    assert_eq!(output.text, "🙂");
}

#[tokio::test]
async fn plan_execution_emits_exact_plan_and_short_result() {
    let root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    let (store, session_id) = session_store();
    let handler = SessionTools::new(Arc::new(NoopAsker), store);
    let call_id = tether_types::ToolCallId::new("plan-call");
    let call = handler
        .prepare(
            "submit_plan",
            r#"{"summary":"Ship","steps":["test"],"files":["src/lib.rs"],"commands":[],"open_questions":[]}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let events = Events(Mutex::new(Vec::new()));
    let mut before_edit = |_: &[std::path::PathBuf]| Ok(());
    let output = handler
        .execute(
            call,
            execute_context(
                &session_id,
                &call_id,
                Some(&events),
                &guard,
                &mut before_edit,
            ),
        )
        .await
        .unwrap();
    assert_eq!(
        output.text,
        "Plan shown to the user. Stop and wait for their decision."
    );
    assert!(matches!(
        events.0.lock().unwrap().as_slice(),
        [CoreEvent::PlanReady { plan, .. }] if plan.summary == "Ship" && plan.files.len() == 1 && plan.files[0] == "src/lib.rs"
    ));
}

#[tokio::test]
async fn todo_execution_replaces_store_and_emits_exact_items() {
    let root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    let (store, session_id) = session_store();
    let handler = SessionTools::new(Arc::new(NoopAsker), Arc::clone(&store));
    let call_id = tether_types::ToolCallId::new("todo-call");
    let call = handler
        .prepare(
            "todo_write",
            r#"{"todos":[{"text":"done","status":"completed"},{"text":"next","status":"pending"}]}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let events = Events(Mutex::new(Vec::new()));
    let mut before_edit = |_: &[std::path::PathBuf]| Ok(());
    let output = handler
        .execute(
            call,
            execute_context(
                &session_id,
                &call_id,
                Some(&events),
                &guard,
                &mut before_edit,
            ),
        )
        .await
        .unwrap();
    assert_eq!(output.text, "checklist updated: 1 of 2 done");
    assert!(matches!(
        events.0.lock().unwrap().as_slice(),
        [CoreEvent::TodoUpdated { items, .. }] if items.len() == 2
    ));
    assert_eq!(store.lock().unwrap().todos(&session_id).unwrap().len(), 2);
}

#[tokio::test]
async fn question_execution_returns_choice_text_and_event() {
    let root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    let (store, session_id) = session_store();
    let handler = SessionTools::new(
        Arc::new(FixedAsker {
            answer: Answer::Answers(vec![QuestionAnswer {
                choices: vec!["A".into()],
                text: None,
                skipped: false,
            }]),
            interactive: true,
        }),
        Arc::clone(&store),
    );
    let call_id = tether_types::ToolCallId::new("question-call");
    let call = handler
        .prepare(
            "ask_user",
            r#"{"question":"Pick","options":["A","B"],"allow_free_text":false}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let events = Events(Mutex::new(Vec::new()));
    let mut before_edit = |_: &[std::path::PathBuf]| Ok(());
    let output = handler
        .execute(
            call,
            execute_context(
                &session_id,
                &call_id,
                Some(&events),
                &guard,
                &mut before_edit,
            ),
        )
        .await
        .unwrap();
    assert_eq!(output.text, "Pick\nQuestion 1 (single choice): chose \"A\"");
    assert!(events.0.lock().unwrap().iter().any(
        |event| matches!(event, CoreEvent::QuestionAsked { question, .. } if question == "Pick")
    ));
}

#[tokio::test]
async fn question_execution_returns_cancel_text() {
    let root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    let (store, session_id) = session_store();
    let cancelled = SessionTools::new(
        Arc::new(FixedAsker {
            answer: Answer::Cancelled,
            interactive: true,
        }),
        store,
    );
    let call_id = tether_types::ToolCallId::new("cancel-call");
    let call = cancelled
        .prepare(
            "ask_user",
            r#"{"question":"Again"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let mut before_edit = |_: &[std::path::PathBuf]| Ok(());
    let output = cancelled
        .execute(
            call,
            execute_context(&session_id, &call_id, None, &guard, &mut before_edit),
        )
        .await
        .unwrap();
    assert_eq!(output.text, "The user did not answer");
}

#[tokio::test]
async fn question_interactive_off_returns_without_an_event() {
    let root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    let (store, session_id) = session_store();
    let handler = SessionTools::new(
        Arc::new(FixedAsker {
            answer: Answer::Answers(vec![QuestionAnswer {
                choices: vec!["unused".into()],
                text: None,
                skipped: false,
            }]),
            interactive: false,
        }),
        store,
    );
    let call_id = tether_types::ToolCallId::new("off-call");
    let call = handler
        .prepare(
            "ask_user",
            r#"{"question":"Unavailable"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let events = Events(Mutex::new(Vec::new()));
    let mut before_edit = |_: &[std::path::PathBuf]| Ok(());
    let output = handler
        .execute(
            call,
            execute_context(
                &session_id,
                &call_id,
                Some(&events),
                &guard,
                &mut before_edit,
            ),
        )
        .await
        .unwrap();
    assert_eq!(
        output.text,
        "No one is available to answer. Continue with your best assumption and say which assumption you made."
    );
    assert!(events.0.lock().unwrap().is_empty());
}
