//! Parsers for supported linter output formats.

use std::path::{Path, PathBuf};

use regex::Regex;
use serde_json::Value;

use super::command::LinterTool;
use crate::{Finding, Severity};

pub(crate) struct ParseOutput {
    pub(crate) findings: Vec<Finding>,
    pub(crate) skipped: Option<String>,
}

pub(crate) fn parse_output(
    tool: LinterTool,
    bytes: &[u8],
    working_dir: &Path,
) -> Result<ParseOutput, String> {
    let text =
        String::from_utf8(bytes.to_owned()).map_err(|_| "output was not UTF-8".to_owned())?;
    let parsed = match tool {
        LinterTool::Ruff => parse_ruff(&text, working_dir)?,
        LinterTool::Eslint => parse_eslint(&text, working_dir)?,
        LinterTool::Shellcheck => parse_shellcheck(&text, working_dir)?,
        LinterTool::Clippy => return Ok(parse_clippy(&text, working_dir)),
        LinterTool::Ktlint => parse_ktlint(&text, working_dir)?,
    };
    Ok(ParseOutput {
        findings: parsed,
        skipped: None,
    })
}

fn parse_ruff(text: &str, working_dir: &Path) -> Result<Vec<Finding>, String> {
    let values: Vec<Value> = serde_json::from_str(text).map_err(|error| error.to_string())?;
    Ok(values
        .into_iter()
        .filter_map(|value| {
            let code = value.get("code")?.as_str()?;
            let location = value.get("location")?;
            let line = json_line(location, "row")?;
            let end_line = match value
                .get("end_location")
                .and_then(|location| json_line(location, "row"))
            {
                Some(end_line) => end_line,
                None => line,
            };
            Some(finding(
                "ruff",
                code,
                path(value.get("filename")?.as_str()?, working_dir),
                line,
                end_line,
                value.get("message")?.as_str()?,
                ruff_severity(code),
            ))
        })
        .collect())
}

fn parse_eslint(text: &str, working_dir: &Path) -> Result<Vec<Finding>, String> {
    let values: Vec<Value> = serde_json::from_str(text).map_err(|error| error.to_string())?;
    Ok(values
        .into_iter()
        .flat_map(|file| {
            let path = file
                .get("filePath")
                .and_then(Value::as_str)
                .map(|value| path(value, working_dir));
            let messages = file
                .get("messages")
                .and_then(Value::as_array)
                .map_or_else(Vec::new, Clone::clone);
            messages.into_iter().filter_map(move |message| {
                let path = path.clone()?;
                let rule = message
                    .get("ruleId")
                    .and_then(Value::as_str)
                    .map_or("unknown", |rule| rule);
                let line = message
                    .get("line")
                    .and_then(Value::as_u64)?
                    .try_into()
                    .ok()?;
                let end_line = match message
                    .get("endLine")
                    .and_then(Value::as_u64)
                    .and_then(|line| line.try_into().ok())
                {
                    Some(end_line) => end_line,
                    None => line,
                };
                Some(finding(
                    "eslint",
                    rule,
                    path,
                    line,
                    end_line,
                    message.get("message")?.as_str()?,
                    eslint_severity(message.get("severity").and_then(Value::as_u64)),
                ))
            })
        })
        .collect())
}

fn parse_shellcheck(text: &str, working_dir: &Path) -> Result<Vec<Finding>, String> {
    let root: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    Ok(root
        .get("comments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|comment| {
            let code = comment.get("code")?.as_i64()?.to_string();
            let line = comment.get("line")?.as_u64()?.try_into().ok()?;
            let end_line = match comment
                .get("endLine")
                .and_then(Value::as_u64)
                .and_then(|line| line.try_into().ok())
            {
                Some(end_line) => end_line,
                None => line,
            };
            Some(finding(
                "shellcheck",
                &code,
                path(comment.get("file")?.as_str()?, working_dir),
                line,
                end_line,
                comment.get("message")?.as_str()?,
                shellcheck_severity(comment.get("level").and_then(Value::as_str)),
            ))
        })
        .collect())
}

fn parse_clippy(text: &str, working_dir: &Path) -> ParseOutput {
    let mut findings = Vec::new();
    let mut malformed = 0;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        match parse_clippy_line(line, working_dir) {
            Ok(Some(value)) => findings.push(value),
            Ok(None) => {}
            Err(()) => malformed += 1,
        }
    }
    ParseOutput {
        findings,
        skipped: (malformed > 0).then(|| format!("skipped {malformed} malformed clippy line(s)")),
    }
}

fn parse_clippy_line(line: &str, working_dir: &Path) -> Result<Option<Finding>, ()> {
    let value = serde_json::from_str::<Value>(line).map_err(|_| ())?;
    if value.get("reason").and_then(Value::as_str) != Some("compiler-message") {
        return Ok(None);
    }
    let message = value.get("message").ok_or(())?;
    let code = message
        .get("code")
        .and_then(|code| code.get("code"))
        .and_then(Value::as_str)
        .ok_or(())?;
    let span = primary_span(message).ok_or(())?;
    let line = span
        .get("line_start")
        .and_then(Value::as_u64)
        .and_then(|line| u32::try_from(line).ok())
        .ok_or(())?;
    let end_line = span
        .get("line_end")
        .and_then(Value::as_u64)
        .and_then(|line| u32::try_from(line).ok())
        .unwrap_or(line);
    let file = span.get("file_name").and_then(Value::as_str).ok_or(())?;
    let message_text = message.get("message").and_then(Value::as_str).ok_or(())?;
    Ok(Some(finding(
        "clippy",
        code,
        path(file, working_dir),
        line,
        end_line,
        message_text,
        compiler_severity(message.get("level").and_then(Value::as_str)),
    )))
}

fn primary_span(message: &Value) -> Option<&Value> {
    let spans = message.get("spans")?.as_array()?;
    spans
        .iter()
        .find(|span| span.get("is_primary") == Some(&Value::Bool(true)))
}

fn parse_ktlint(text: &str, working_dir: &Path) -> Result<Vec<Finding>, String> {
    let pattern = Regex::new(r"^(.+):(\d+):(\d+):\s*(.*)$").map_err(|error| error.to_string())?;
    Ok(text
        .lines()
        .filter_map(|line| {
            let captures = pattern.captures(line)?;
            let line_number = captures.get(2)?.as_str().parse().ok()?;
            let message = captures.get(4)?.as_str();
            let raw_code = message
                .split_once('(')
                .and_then(|(_, rest)| rest.split(')').next())
                .or_else(|| {
                    message
                        .split_once('[')
                        .and_then(|(_, rest)| rest.split(']').next())
                })
                .unwrap_or("unknown");
            let code = raw_code
                .rsplit_once(':')
                .map_or_else(|| raw_code.to_owned(), |(_, rule)| rule.to_owned());
            Some(finding(
                "ktlint",
                &code,
                path(captures.get(1)?.as_str(), working_dir),
                line_number,
                line_number,
                message,
                if message.to_ascii_lowercase().contains("warning") {
                    Severity::Warn
                } else {
                    Severity::Block
                },
            ))
        })
        .collect())
}

fn finding(
    tool: &str,
    code: &str,
    path: PathBuf,
    line: u32,
    end_line: u32,
    message: &str,
    severity: Severity,
) -> Finding {
    Finding {
        rule_id: format!("lint.{tool}.{code}"),
        severity,
        path,
        line,
        end_line: end_line.max(line),
        message: message.to_owned(),
        advice: "Fix the linter finding.".to_owned(),
    }
}

fn path(value: &str, working_dir: &Path) -> PathBuf {
    let path = Path::new(value);
    path.strip_prefix(working_dir)
        .map_or_else(|_| path.to_path_buf(), Path::to_path_buf)
}

fn json_line(value: &Value, key: &str) -> Option<u32> {
    value.get(key)?.as_u64()?.try_into().ok()
}

fn ruff_severity(code: &str) -> Severity {
    match code.chars().next() {
        Some('E' | 'F') => Severity::Block,
        Some('W') => Severity::Warn,
        _ => Severity::Info,
    }
}

fn eslint_severity(value: Option<u64>) -> Severity {
    match value {
        Some(2) => Severity::Block,
        Some(1) => Severity::Warn,
        _ => Severity::Info,
    }
}

fn shellcheck_severity(value: Option<&str>) -> Severity {
    match value {
        Some("error") => Severity::Block,
        Some("warning") => Severity::Warn,
        _ => Severity::Info,
    }
}

fn compiler_severity(value: Option<&str>) -> Severity {
    match value {
        Some("error") => Severity::Block,
        Some("warning") => Severity::Warn,
        _ => Severity::Info,
    }
}
