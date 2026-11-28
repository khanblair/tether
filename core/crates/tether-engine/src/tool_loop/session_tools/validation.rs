//! Argument validation for session tools.

use serde_json::{Value, json};
use tether_types::{QuestionItem, QuestionOption, TodoItem, TodoStatus};

use super::{ASK_TOOL, PLAN_TOOL, TODO_TOOL};
use crate::tool_loop::PrepareContext;

pub(super) fn schema(name: &str) -> Value {
    match name {
        TODO_TOOL => {
            json!({"type":"object","properties":{"todos":{"type":"array","minItems":1,"maxItems":30,"items":{"type":"object","properties":{"text":{"type":"string","minLength":1,"maxLength":200},"status":{"type":"string","enum":["pending","in_progress","completed"]}},"required":["text","status"],"additionalProperties":false}}},"required":["todos"],"additionalProperties":false})
        }
        ASK_TOOL => {
            json!({"type":"object","properties":{"questions":{"type":"array","minItems":1,"maxItems":4,"items":{"type":"object","properties":{"header":{"type":"string","maxLength":12},"question":{"type":"string","minLength":1,"maxLength":500},"multi_select":{"type":"boolean"},"options":{"type":"array","minItems":2,"maxItems":4},"allow_other":{"type":"boolean"}},"required":["question"],"additionalProperties":false}},"question":{"type":"string","minLength":1,"maxLength":500},"options":{"type":"array","items":{"type":"string","minLength":1,"maxLength":60}},"allow_free_text":{"type":"boolean"}},"additionalProperties":false})
        }
        PLAN_TOOL => {
            json!({"type":"object","properties":{"summary":{"type":"string","minLength":1,"maxLength":400},"steps":{"type":"array","minItems":1,"maxItems":30,"items":{"type":"string","minLength":1,"maxLength":300}},"files":{"type":"array","maxItems":50,"items":{"type":"string"}},"commands":{"type":"array","maxItems":20,"items":{"type":"string"}},"open_questions":{"type":"array","maxItems":10,"items":{"type":"string"}}},"required":["summary","steps"],"additionalProperties":false})
        }
        _ => Value::Null,
    }
}

pub(super) fn object(args: &str) -> Result<serde_json::Map<String, Value>, String> {
    serde_json::from_str::<Value>(args)
        .map_err(|_| "invalid JSON arguments".to_owned())?
        .as_object()
        .cloned()
        .ok_or_else(|| "tool arguments must be an object".into())
}

fn check_fields(object: &serde_json::Map<String, Value>, allowed: &[&str]) -> Result<(), String> {
    object
        .keys()
        .find(|key| !allowed.contains(&key.as_str()))
        .map_or(Ok(()), |key| Err(format!("unknown tool argument: {key}")))
}

pub(super) fn required_string<'a>(
    object: &'a serde_json::Map<String, Value>,
    key: &str,
) -> Result<&'a str, String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} must be a string"))
}

pub(super) fn strings(
    object: &serde_json::Map<String, Value>,
    key: &str,
) -> Result<Vec<String>, String> {
    object
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{key} must be an array"))?
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("each {key} item must be a string"))
        })
        .collect()
}

fn optional_strings(
    object: &serde_json::Map<String, Value>,
    key: &str,
) -> Result<Vec<String>, String> {
    object
        .get(key)
        .map_or(Ok(Vec::new()), |_| strings(object, key))
}

fn bounded(value: &str, key: &str, min: usize, max: usize) -> Result<(), String> {
    if (min..=max).contains(&value.chars().count()) {
        Ok(())
    } else {
        Err(format!("{key} must contain {min} to {max} characters"))
    }
}

fn bounded_list(values: &[String], key: &str, min: usize, max: usize) -> Result<(), String> {
    if (min..=max).contains(&values.len()) {
        Ok(())
    } else {
        Err(format!("{key} must contain {min} to {max} items"))
    }
}

pub(super) fn prepare_todos(
    object: &serde_json::Map<String, Value>,
) -> Result<(String, Value), String> {
    check_fields(object, &["todos"])?;
    let todos = object
        .get("todos")
        .and_then(Value::as_array)
        .ok_or("todos must be an array")?;
    if !(1..=30).contains(&todos.len()) {
        return Err("todos must contain 1 to 30 items".into());
    }
    let mut items = Vec::with_capacity(todos.len());
    let mut active = 0;
    for todo in todos {
        let item = todo.as_object().ok_or("each todo must be an object")?;
        if item.len() != 2 || !item.contains_key("text") || !item.contains_key("status") {
            return Err("each todo needs only text and status".into());
        }
        let text = required_string(item, "text")?;
        bounded(text, "todo text", 1, 200)?;
        let status = required_string(item, "status")?
            .parse::<TodoStatus>()
            .map_err(|_| "status must be pending, in_progress, or completed")?;
        if status == TodoStatus::InProgress {
            active += 1;
        }
        items.push(TodoItem {
            text: text.into(),
            status,
        });
    }
    if active > 1 {
        return Err("todos may contain at most one in_progress item".into());
    }
    let payload = json!(
        items
            .iter()
            .map(|item| json!({"text": item.text, "status": item.status.as_str()}))
            .collect::<Vec<_>>()
    );
    Ok((
        format!("checklist ({} items)", items.len()),
        json!({"todos": payload}),
    ))
}

pub(super) fn prepare_question(
    object: &serde_json::Map<String, Value>,
) -> Result<(String, Value), String> {
    let questions = if object.contains_key("questions") {
        check_fields(object, &["questions"])?;
        parse_question_list(object.get("questions"))?
    } else {
        parse_legacy_question(object)?
    };
    let target = questions
        .first()
        .map_or_else(String::new, |question| question.question.clone());
    Ok((
        target,
        json!({"questions": questions.iter().map(question_value).collect::<Vec<_>>() }),
    ))
}

pub(super) fn question_items(value: &Value) -> Result<Vec<QuestionItem>, String> {
    parse_question_list(value.get("questions"))
}

fn parse_legacy_question(
    object: &serde_json::Map<String, Value>,
) -> Result<Vec<QuestionItem>, String> {
    check_fields(object, &["question", "options", "allow_free_text"])?;
    let question = required_string(object, "question")?;
    bounded(question, "question", 1, 500)?;
    let options = object
        .get("options")
        .map_or(Ok(Vec::new()), |_| strings(object, "options"))?;
    let allow_other = match object.get("allow_free_text") {
        Some(value) => value.as_bool().ok_or("allow_free_text must be a boolean")?,
        None => true,
    };
    validate_options(&options, allow_other)?;
    Ok(vec![QuestionItem {
        header: None,
        question: question.into(),
        multi_select: false,
        options: options
            .into_iter()
            .map(|label| QuestionOption {
                label,
                description: None,
            })
            .collect(),
        allow_other,
    }])
}

fn parse_question_list(value: Option<&Value>) -> Result<Vec<QuestionItem>, String> {
    let values = value
        .and_then(Value::as_array)
        .ok_or("questions must be an array")?;
    if !(1..=4).contains(&values.len()) {
        return Err("ask_user accepts 1 to 4 questions".into());
    }
    values.iter().map(parse_question).collect()
}

fn parse_question(value: &Value) -> Result<QuestionItem, String> {
    let object = value.as_object().ok_or("each question must be an object")?;
    check_fields(
        object,
        &[
            "header",
            "question",
            "multi_select",
            "options",
            "allow_other",
        ],
    )?;
    let question = required_string(object, "question")?;
    bounded(question, "question", 1, 500)?;
    let header = match object.get("header") {
        None | Some(Value::Null) => None,
        Some(value) => {
            let header = value
                .as_str()
                .ok_or_else(|| "header must be a string".to_owned())?;
            at_most(header, "a header", 12)?;
            Some(header.to_owned())
        }
    };
    let multi_select = object.get("multi_select").map_or(Ok(false), |value| {
        value.as_bool().ok_or("multi_select must be a boolean")
    })?;
    let allow_other = object.get("allow_other").map_or(Ok(true), |value| {
        value.as_bool().ok_or("allow_other must be a boolean")
    })?;
    let options = object
        .get("options")
        .map_or(Ok(Vec::new()), parse_options)?;
    validate_question_options(&options, allow_other)?;
    Ok(QuestionItem {
        header,
        question: question.into(),
        multi_select,
        options,
        allow_other,
    })
}

fn parse_options(value: &Value) -> Result<Vec<QuestionOption>, String> {
    value
        .as_array()
        .ok_or("options must be an array")?
        .iter()
        .map(|value| match value {
            Value::String(label) => Ok(QuestionOption {
                label: label.clone(),
                description: None,
            }),
            Value::Object(object) => {
                check_fields(object, &["label", "description"])?;
                let label = required_string(object, "label")?.to_owned();
                let description = match object.get("description") {
                    None | Some(Value::Null) => None,
                    Some(value) => Some(
                        value
                            .as_str()
                            .ok_or("description must be a string")?
                            .to_owned(),
                    ),
                };
                Ok(QuestionOption { label, description })
            }
            _ => Err("each option must be a string or object".into()),
        })
        .collect()
}

fn validate_options(options: &[String], allow_other: bool) -> Result<(), String> {
    if options.is_empty() && allow_other {
        return Ok(());
    }
    if !(2..=4).contains(&options.len()) {
        return Err("each question needs 2 to 4 options (or none with allow_other)".into());
    }
    for option in options {
        if option.is_empty() {
            return Err("an option label must contain 1 to 60 characters".into());
        }
        at_most(option, "an option label", 60)?;
    }
    duplicate_labels(options.iter().map(String::as_str))
}

fn validate_question_options(options: &[QuestionOption], allow_other: bool) -> Result<(), String> {
    if options.is_empty() && allow_other {
        return Ok(());
    }
    if !(2..=4).contains(&options.len()) {
        return Err("each question needs 2 to 4 options (or none with allow_other)".into());
    }
    for option in options {
        if option.label.is_empty() {
            return Err("an option label must contain 1 to 60 characters".into());
        }
        at_most(&option.label, "an option label", 60)?;
        if let Some(description) = &option.description {
            at_most(description, "a description", 140)?;
        }
    }
    duplicate_labels(options.iter().map(|option| option.label.as_str()))
}

fn at_most(value: &str, key: &str, max: usize) -> Result<(), String> {
    if value.chars().count() <= max {
        Ok(())
    } else {
        Err(format!("{key} is at most {max} characters"))
    }
}

fn duplicate_labels<'a>(labels: impl Iterator<Item = &'a str>) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    if labels.into_iter().any(|label| !seen.insert(label)) {
        Err("option labels must be unique within each question".into())
    } else {
        Ok(())
    }
}

fn question_value(question: &QuestionItem) -> Value {
    json!({
        "header": question.header,
        "question": question.question,
        "multi_select": question.multi_select,
        "options": question.options.iter().map(|option| json!({
            "label": option.label,
            "description": option.description,
        })).collect::<Vec<_>>(),
        "allow_other": question.allow_other,
    })
}

pub(super) fn prepare_plan(
    object: &serde_json::Map<String, Value>,
    context: &PrepareContext<'_>,
) -> Result<(String, Value), String> {
    check_fields(
        object,
        &["summary", "steps", "files", "commands", "open_questions"],
    )?;
    let summary = required_string(object, "summary")?;
    bounded(summary, "summary", 1, 400)?;
    let steps = strings(object, "steps")?;
    bounded_list(&steps, "steps", 1, 30)?;
    for step in &steps {
        bounded(step, "step", 1, 300)?;
    }
    let files = optional_strings(object, "files")?;
    if files.len() > 50 {
        return Err("files must contain 0 to 50 items".into());
    }
    let files = files
        .into_iter()
        .map(|file| guarded_path(context, &file))
        .collect::<Result<Vec<_>, _>>()?;
    let commands = optional_strings(object, "commands")?;
    if commands.len() > 20 {
        return Err("commands must contain 0 to 20 items".into());
    }
    let questions = optional_strings(object, "open_questions")?;
    if questions.len() > 10 {
        return Err("open_questions must contain 0 to 10 items".into());
    }
    Ok((
        "plan".into(),
        json!({"summary":summary,"steps":steps,"files":files,"commands":commands,"open_questions":questions}),
    ))
}

fn guarded_path(context: &PrepareContext<'_>, path: &str) -> Result<String, String> {
    if path.is_empty() || std::path::Path::new(path).is_absolute() {
        return Err("files must contain workspace-relative paths".into());
    }
    let resolved = context
        .guard
        .resolve(path)
        .map_err(|_| "files must contain workspace-relative paths".to_owned())?;
    resolved
        .strip_prefix(context.guard.root())
        .map_err(|_| "files must contain workspace-relative paths".into())
        .map(|path| path.to_string_lossy().replace('\\', "/"))
}
