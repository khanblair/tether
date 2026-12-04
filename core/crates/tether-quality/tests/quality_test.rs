//! Quality rule and manifest tests.

use std::collections::BTreeMap;
use std::path::PathBuf;

use tether_quality::{
    Batch, FileChange, ProjectManifest, Registry, Severity, Thresholds, changed_lines,
};

fn change(path: &str, old: Option<&str>, new: Option<&str>) -> FileChange {
    FileChange {
        path: PathBuf::from(path),
        old_text: old.map(str::to_owned),
        new_text: new.map(str::to_owned),
    }
}

#[test]
fn changed_lines_covers_new_middle_and_end_lines() {
    assert_eq!(changed_lines(Some("a\nb\nc"), Some("a\nx\nc")), vec![2..=2]);
    assert_eq!(changed_lines(Some("a\nb"), Some("a\nb\nc")), vec![3..=3]);
    assert_eq!(changed_lines(None, Some("a\nb")), vec![1..=2]);
    assert_eq!(changed_lines(Some("a\nb\nc\nd"), Some("a\nd")), vec![2..=2]);
    assert_eq!(changed_lines(Some("a\nb\nc"), Some("a")), vec![1..=1]);
}

#[test]
fn registry_reports_changed_python_rules() {
    let source = "# TODO: implement\ndef _unused(value, other, third, fourth, fifth, sixth):\n    pass\nprint(42)\n";
    let batch = Batch {
        files: vec![change("sample.py", None, Some(source))],
    };
    let findings =
        Registry::default().run(&batch, &Thresholds::default(), &ProjectManifest::default());
    let ids: Vec<_> = findings
        .iter()
        .map(|finding| finding.rule_id.as_str())
        .collect();
    assert!(ids.contains(&"slop.placeholder_body"));
    assert!(ids.contains(&"smell.debug_print"));
    assert!(ids.contains(&"smell.todo_without_issue"));
}

#[test]
fn registry_filters_outside_changes_and_applies_settings() {
    let old = "def _unused():\n    return 4\n\n\ndef _other():\n    return 5\n";
    let new = "def _unused():\n    return 4\n\n\ndef _other():\n    return 6\n";
    let mut thresholds = Thresholds {
        max_findings: 1,
        ..Thresholds::default()
    };
    thresholds
        .disabled_rules
        .insert("smell.dead_code".to_owned());
    thresholds
        .severity_overrides
        .insert("smell.magic_number".to_owned(), Severity::Info);
    let findings = Registry::default().run(
        &Batch {
            files: vec![change("sample.py", Some(old), Some(new))],
        },
        &thresholds,
        &ProjectManifest::default(),
    );
    assert!(findings.len() <= 1);
    assert!(
        findings
            .iter()
            .all(|finding| finding.rule_id != "smell.dead_code")
    );
}

#[test]
fn registry_drops_a_finding_outside_the_changed_lines() {
    let old = "# TODO: finish this branch\nvalue = 1\n";
    let new = "# TODO: finish this branch\nvalue = 2\n";
    let findings = Registry::default().run(
        &Batch {
            files: vec![change("sample.py", Some(old), Some(new))],
        },
        &Thresholds::default(),
        &ProjectManifest::default(),
    );
    assert!(
        !findings
            .iter()
            .any(|finding| finding.rule_id == "smell.todo_without_issue")
    );
}

#[test]
fn file_length_reports_only_when_the_edit_crosses_the_limit() {
    let old = (0..400).map(|_| "x").collect::<Vec<_>>().join("\n");
    let new = format!("{old}\nx");
    let batch = Batch {
        files: vec![change("large.py", Some(&old), Some(&new))],
    };
    let findings =
        Registry::default().run(&batch, &Thresholds::default(), &ProjectManifest::default());
    assert!(
        findings
            .iter()
            .any(|finding| { finding.rule_id == "smell.file_length" && finding.line == 1 })
    );

    assert!(!has_file_length("large.py", Some(&new), Some(&new)));

    let old_already_large = (0..401).map(|_| "x").collect::<Vec<_>>().join("\n");
    let new_already_large = format!("{old_already_large}\nx");
    assert!(!has_file_length(
        "large.py",
        Some(&old_already_large),
        Some(&new_already_large)
    ));

    assert!(has_file_length("new.py", None, Some(&new)));
}

fn has_file_length(path: &str, old: Option<&str>, new: Option<&str>) -> bool {
    Registry::default()
        .run(
            &Batch {
                files: vec![change(path, old, new)],
            },
            &Thresholds::default(),
            &ProjectManifest::default(),
        )
        .iter()
        .any(|finding| finding.rule_id == "smell.file_length")
}

#[test]
fn file_length_is_not_suppressed_by_a_parse_error_at_line_one() {
    let old = (0..400).map(|_| "value = 1").collect::<Vec<_>>().join("\n");
    let new = format!("def broken(:\n{old}");
    let findings = Registry::default().run(
        &Batch {
            files: vec![change("broken.py", Some(&old), Some(&new))],
        },
        &Thresholds::default(),
        &ProjectManifest::default(),
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.rule_id == "smell.file_length")
    );
}

#[test]
fn deleted_test_findings_still_use_the_deleted_file_range() {
    let batch = Batch {
        files: vec![
            change(
                "thing.py",
                Some("def run(value):\n    return value\n"),
                Some("def run(value):\n    return value + value\n"),
            ),
            change(
                "test_thing.py",
                Some("def test_run():\n    assert run()\n"),
                None,
            ),
        ],
    };
    let findings =
        Registry::default().run(&batch, &Thresholds::default(), &ProjectManifest::default());
    assert!(
        findings.iter().any(|finding| {
            finding.rule_id == "slop.test_removed_or_skipped" && finding.line == 1
        })
    );
}

#[test]
fn removed_test_findings_use_the_removed_test_line() {
    let old_test = "# keep\ndef test_keep():\n    assert run()\n# old-only\ndef test_old():\n    assert run()\ndef test_after():\n    assert run()\n";
    let new_test = "# inserted\n# keep\ndef test_keep():\n    assert run()\ndef test_after():\n    assert run()\n";
    let findings = Registry::default().run(
        &Batch {
            files: vec![
                change(
                    "thing.py",
                    Some("def run(value):\n    return value\n"),
                    Some("def run(value):\n    return value + value\n"),
                ),
                change("test_thing.py", Some(old_test), Some(new_test)),
            ],
        },
        &Thresholds::default(),
        &ProjectManifest::default(),
    );
    assert!(
        findings.iter().any(|finding| {
            finding.rule_id == "slop.test_removed_or_skipped" && finding.line == 4
        })
    );
}

#[test]
fn removed_test_at_end_uses_the_last_surviving_line() {
    let findings = Registry::default().run(
        &Batch {
            files: vec![
                change(
                    "thing.py",
                    Some("def run():\n    return 1\n"),
                    Some("def run():\n    return 2\n"),
                ),
                change(
                    "test_thing.py",
                    Some("def test_keep():\n    assert run()\ndef test_old():\n    assert run()\n"),
                    Some("def test_keep():\n    assert run()\n"),
                ),
            ],
        },
        &Thresholds::default(),
        &ProjectManifest::default(),
    );
    assert!(
        findings.iter().any(|finding| {
            finding.rule_id == "slop.test_removed_or_skipped" && finding.line == 2
        })
    );
}

#[test]
fn deleted_test_blocks_with_code_change() {
    let batch = Batch {
        files: vec![
            change(
                "thing.py",
                Some("def run():\n    return 1\n"),
                Some("def run():\n    return 2\n"),
            ),
            change(
                "test_thing.py",
                Some("def test_run():\n    assert run()\n"),
                None,
            ),
        ],
    };
    let findings =
        Registry::default().run(&batch, &Thresholds::default(), &ProjectManifest::default());
    assert!(
        findings
            .iter()
            .any(|finding| finding.rule_id == "slop.test_removed_or_skipped"
                && finding.severity == Severity::Block)
    );
}

#[test]
fn manifest_reader_collects_supported_packages() {
    let files = BTreeMap::from([
        ("Cargo.toml", "[dependencies]\nserde-json = \"1\"\n"),
        ("package.json", "{\"dependencies\":{\"react\":\"1\"}}"),
        ("requirements.txt", "requests==1\n"),
        (
            "go.mod",
            "module example.com/app\nrequire example.com/lib v1\n",
        ),
    ]);
    let manifest = tether_quality::manifest_from_files(&|path| {
        files.get(path).map(|value| (*value).to_owned())
    });
    assert!(manifest.declared_packages.contains("serde_json"));
    assert!(manifest.declared_packages.contains("react"));
    assert!(manifest.declared_packages.contains("requests"));
    assert!(manifest.declared_packages.contains("example.com/app"));
}

#[cfg(not(feature = "swift"))]
#[test]
fn registry_reports_one_unavailable_language_finding_per_language() {
    use std::path::Path;

    let python =
        "# TODO: implement\ndef _unused(value, other, third, fourth, fifth, sixth):\n    pass\n";
    let findings = Registry::default().run(
        &Batch {
            files: vec![
                change("first.swift", None, Some("let value = 1\n")),
                change("second.swift", None, Some("let other = 2\n")),
                change("sample.py", None, Some(python)),
            ],
        },
        &Thresholds::default(),
        &ProjectManifest::default(),
    );
    let unavailable: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule_id == "quality.language_unavailable")
        .collect();
    assert_eq!(unavailable.len(), 1);
    assert_eq!(unavailable[0].path, PathBuf::from("first.swift"));
    assert_eq!(unavailable[0].line, 1);
    assert_eq!(unavailable[0].severity, Severity::Info);
    assert_eq!(
        unavailable[0].message,
        "Syntax rules were skipped for Swift files: the grammar is not included in this build."
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.path == Path::new("sample.py"))
    );
}

#[test]
fn quality_config_changes_threshold_severity_and_enabled_rules_between_runs() {
    let source = format!(
        "def long_function(value):\n{}\n    return value\n",
        (0..60)
            .map(|_| "    value = value + value")
            .collect::<Vec<_>>()
            .join("\n")
    );
    let batch = Batch {
        files: vec![change("sample.py", None, Some(&source))],
    };
    let threshold_table = |config: &str| {
        let root: toml::Table = config.parse().expect("valid TOML");
        let quality = root
            .get("quality")
            .and_then(toml::Value::as_table)
            .expect("quality table");
        Thresholds::from_table(quality).0
    };

    let strict = threshold_table(
        "[quality]\nfunction_lines = 50\n[quality.severity]\nsmell.function_length = \"block\"\n",
    );
    let relaxed = threshold_table("[quality]\nfunction_lines = 80\n");
    let disabled = threshold_table("[quality]\nenabled = false\n");
    let strict_findings = Registry::default().run(&batch, &strict, &ProjectManifest::default());
    let relaxed_findings = Registry::default().run(&batch, &relaxed, &ProjectManifest::default());
    let disabled_findings = Registry::default().run(&batch, &disabled, &ProjectManifest::default());
    let strict_finding = strict_findings
        .iter()
        .find(|finding| finding.rule_id == "smell.function_length")
        .expect("strict threshold finding");
    assert_eq!(strict_finding.severity, Severity::Block);
    assert!(
        !relaxed_findings
            .iter()
            .any(|finding| finding.rule_id == "smell.function_length")
    );
    assert!(
        !disabled_findings
            .iter()
            .any(|finding| finding.rule_id == "smell.function_length")
    );
}

#[test]
fn severity_overrides_accept_linter_rules_but_reject_other_unknown_ids() {
    let table: toml::Table = r#"
[severity]
"lint.eslint.no-any" = "block"
"unknown.rule" = "info"
"#
    .parse()
    .expect("valid TOML");
    let (thresholds, issues) = Thresholds::from_table(&table);
    assert_eq!(
        thresholds.severity_overrides.get("lint.eslint.no-any"),
        Some(&Severity::Block)
    );
    assert!(
        issues
            .iter()
            .any(|issue| issue.key == "severity.unknown.rule")
    );
    assert!(!thresholds.severity_overrides.contains_key("unknown.rule"));
}

#[cfg(feature = "swift")]
#[test]
fn registry_does_not_report_an_unavailable_swift_grammar() {
    let findings = Registry::default().run(
        &Batch {
            files: vec![change("sample.swift", None, Some("let value = 1\n"))],
        },
        &Thresholds::default(),
        &ProjectManifest::default(),
    );
    assert!(
        !findings
            .iter()
            .any(|finding| finding.rule_id == "quality.language_unavailable")
    );
}
