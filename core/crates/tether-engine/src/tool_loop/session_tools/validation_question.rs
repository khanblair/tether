//! Argument validation for the ask_user question tool.

use serde_json::{Value, json};
use tether_types::{QuestionItem, QuestionOption};

use super::validation::{bounded, check_fields, required_string, strings};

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
