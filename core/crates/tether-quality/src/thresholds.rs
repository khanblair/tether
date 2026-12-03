//! Quality thresholds and configuration parsing.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use crate::{Severity, rules};

/// A recoverable quality configuration issue.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfigIssue {
    /// The setting that caused the issue.
    pub key: String,
    /// The reason the value was not used.
    pub reason: String,
    /// Alias for callers that use the engine configuration vocabulary.
    pub message: String,
}

/// Configurable thresholds and rule settings.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Thresholds {
    /// Whether the quality gate is active.
    pub enabled: bool,
    /// Maximum function lines.
    pub function_lines: u32,
    /// Maximum Kotlin composable lines.
    pub kotlin_composable_lines: u32,
    /// Maximum nesting depth.
    pub nesting: u32,
    /// Maximum function parameters.
    pub parameters: u32,
    /// Maximum ordinary file lines.
    pub file_lines: u32,
    /// Maximum test-only file lines.
    pub test_file_lines: u32,
    /// Minimum duplicate line run.
    pub duplicate_lines: u32,
    /// Maximum fields in a type.
    pub struct_fields: u32,
    /// Maximum functions in a type.
    pub struct_functions: u32,
    /// Per-rule severity overrides.
    pub severity_overrides: BTreeMap<String, Severity>,
    /// Disabled rule identifiers.
    pub disabled_rules: BTreeSet<String>,
    /// Maximum findings returned by a registry run.
    pub max_findings: usize,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            enabled: true,
            function_lines: 50,
            kotlin_composable_lines: 80,
            nesting: 3,
            parameters: 5,
            file_lines: 400,
            test_file_lines: 800,
            duplicate_lines: 10,
            struct_fields: 12,
            struct_functions: 20,
            severity_overrides: BTreeMap::new(),
            disabled_rules: BTreeSet::new(),
            max_findings: 200,
        }
    }
}

impl Thresholds {
    /// Parses a `[quality]` table, retaining defaults for invalid values.
    #[must_use]
    pub fn from_table(table: &Table) -> (Self, Vec<ConfigIssue>) {
        let mut result = Self::default();
        let mut issues = Vec::new();
        for (key, value) in table {
            match key.as_str() {
                "enabled" => set_enabled(&mut result.enabled, key, value, &mut issues),
                "function_lines" => set_limit(&mut result.function_lines, key, value, &mut issues),
                "kotlin_composable_lines" => {
                    set_limit(&mut result.kotlin_composable_lines, key, value, &mut issues);
                }
                "nesting" => set_limit(&mut result.nesting, key, value, &mut issues),
                "parameters" => set_limit(&mut result.parameters, key, value, &mut issues),
                "file_lines" => set_limit(&mut result.file_lines, key, value, &mut issues),
                "test_file_lines" => {
                    set_limit(&mut result.test_file_lines, key, value, &mut issues);
                }
                "duplicate_lines" => {
                    set_limit(&mut result.duplicate_lines, key, value, &mut issues);
                }
                "struct_fields" => {
                    set_limit(&mut result.struct_fields, key, value, &mut issues);
                }
                "struct_functions" => {
                    set_limit(&mut result.struct_functions, key, value, &mut issues);
                }
                "max_findings" => {
                    set_max_findings(&mut result.max_findings, key, value, &mut issues);
                }
                "disable" => parse_disabled(&mut result.disabled_rules, key, value, &mut issues),
                "severity" => {
                    parse_severity(&mut result.severity_overrides, key, value, &mut issues);
                }
                _ => issues.push(issue(key, "unknown quality setting")),
            }
        }
        (result, issues)
    }

    /// Merges a global quality table with a project table.
    #[must_use]
    pub fn merge(global: &Table, project: &Table) -> (Self, Vec<ConfigIssue>) {
        let mut merged = global.clone();
        for (key, value) in project {
            if key == "severity" {
                let mut severity = merged
                    .remove(key)
                    .and_then(|value| value.as_table().cloned())
                    .unwrap_or_default();
                if let Some(project_severity) = value.as_table() {
                    severity.extend(project_severity.clone());
                }
                merged.insert(key.clone(), Value::Table(severity));
            } else {
                merged.insert(key.clone(), value.clone());
            }
        }
        Self::from_table(&merged)
    }
}

fn set_enabled(target: &mut bool, key: &str, value: &Value, issues: &mut Vec<ConfigIssue>) {
    match value.as_bool() {
        Some(value) => *target = value,
        None => issues.push(issue(key, "must be a boolean")),
    }
}

fn set_limit(target: &mut u32, key: &str, value: &Value, issues: &mut Vec<ConfigIssue>) {
    match value.as_integer() {
        Some(value) => match u32::try_from(value) {
            Ok(value) if (1..=10_000).contains(&value) => *target = value,
            _ => issues.push(issue(key, "must be in the range 1..=10000")),
        },
        None => issues.push(issue(key, "must be an integer")),
    }
}

fn set_max_findings(target: &mut usize, key: &str, value: &Value, issues: &mut Vec<ConfigIssue>) {
    match value.as_integer() {
        Some(value) => match usize::try_from(value) {
            Ok(value) if (1..=10_000).contains(&value) => *target = value,
            _ => issues.push(issue(key, "must be in the range 1..=10000")),
        },
        None => issues.push(issue(key, "must be an integer")),
    }
}

fn parse_disabled(
    target: &mut BTreeSet<String>,
    key: &str,
    value: &Value,
    issues: &mut Vec<ConfigIssue>,
) {
    let Some(values) = value.as_array() else {
        issues.push(issue(key, "must be an array of rule ids"));
        return;
    };
    for value in values {
        let Some(rule_id) = value.as_str() else {
            issues.push(issue(key, "must contain only rule ids"));
            continue;
        };
        if rules::is_known_rule_id(rule_id) {
            target.insert(rule_id.to_owned());
        } else {
            issues.push(issue(key, &format!("unknown rule id: {rule_id}")));
        }
    }
}

fn parse_severity(
    target: &mut BTreeMap<String, Severity>,
    key: &str,
    value: &Value,
    issues: &mut Vec<ConfigIssue>,
) {
    let Some(values) = value.as_table() else {
        issues.push(issue(key, "must be a table of rule severities"));
        return;
    };
    for (rule_id, value) in values {
        parse_severity_entry(
            target,
            &format!("severity.{rule_id}"),
            rule_id,
            value,
            issues,
        );
    }
}

fn parse_severity_entry(
    target: &mut BTreeMap<String, Severity>,
    issue_key: &str,
    rule_id: &str,
    value: &Value,
    issues: &mut Vec<ConfigIssue>,
) {
    if let Some(values) = value.as_table() {
        for (nested_id, nested_value) in values {
            parse_severity_entry(
                target,
                &format!("{issue_key}.{nested_id}"),
                &format!("{rule_id}.{nested_id}"),
                nested_value,
                issues,
            );
        }
        return;
    }
    if !rules::is_known_rule_id(rule_id) {
        issues.push(issue(issue_key, "unknown rule id"));
        return;
    }
    let Some(name) = value.as_str() else {
        issues.push(issue(issue_key, "must be info, warn, or block"));
        return;
    };
    let Some(severity) = parse_severity_name(name) else {
        issues.push(issue(issue_key, "must be info, warn, or block"));
        return;
    };
    target.insert(rule_id.to_owned(), severity);
}

fn parse_severity_name(name: &str) -> Option<Severity> {
    match name {
        "info" => Some(Severity::Info),
        "warn" => Some(Severity::Warn),
        "block" => Some(Severity::Block),
        _ => None,
    }
}

fn issue(key: &str, reason: &str) -> ConfigIssue {
    ConfigIssue {
        key: key.to_owned(),
        reason: reason.to_owned(),
        message: reason.to_owned(),
    }
}
