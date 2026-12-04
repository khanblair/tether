//! One bad and one good fixture for every built-in smell and slop rule.

use std::fs;
use std::path::{Path, PathBuf};

use tether_quality::{Batch, FileChange, ProjectManifest, Registry, Thresholds};

#[test]
fn every_smell_and_slop_fixture_has_the_expected_result() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rules");
    let mut directories = fs::read_dir(&root)
        .expect("rules fixture root")
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.path())
        .collect::<Vec<_>>();
    directories.sort();
    assert_eq!(
        directories.len(),
        25,
        "every rule needs one fixture directory"
    );
    for directory in directories {
        check_rule_fixtures(&directory);
    }
}

fn check_rule_fixtures(directory: &Path) {
    let rule_id = directory
        .file_name()
        .and_then(|name| name.to_str())
        .expect("rule fixture directory name");
    let files = fs::read_dir(directory)
        .expect("rule fixture directory")
        .flatten()
        .map(|entry| entry.path())
        .collect::<Vec<_>>();
    let bad = files.iter().find(|path| has_prefix(path, "bad."));
    let good = files.iter().find(|path| has_prefix(path, "good."));
    assert!(bad.is_some(), "{rule_id} has no bad fixture");
    assert!(good.is_some(), "{rule_id} has no good fixture");
    let bad_findings = run_fixture(rule_id, bad.expect("bad fixture"), true);
    assert!(
        bad_findings
            .iter()
            .any(|finding| finding.rule_id == rule_id),
        "{rule_id} bad fixture findings: {:?}",
        bad_findings
            .iter()
            .map(|finding| &finding.rule_id)
            .collect::<Vec<_>>()
    );
    assert!(
        bad_findings
            .iter()
            .filter(|finding| finding.rule_id == rule_id)
            .all(|finding| finding.line > 0)
    );
    let good_findings = run_fixture(rule_id, good.expect("good fixture"), false);
    assert!(
        !good_findings
            .iter()
            .any(|finding| finding.rule_id == rule_id)
    );
}

fn run_fixture(rule_id: &str, path: &Path, bad: bool) -> Vec<tether_quality::Finding> {
    let source = if rule_id == "smell.file_length" && !bad {
        let template = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rules/smell.file_length/bad.py"),
        )
        .expect("file length fixture template");
        template.lines().take(399).collect::<Vec<_>>().join("\n") + "\n"
    } else {
        fs::read_to_string(path).expect("fixture source")
    };
    let file_name = path.file_name().expect("fixture file name");
    let relative = if rule_id == "slop.test_snapshot_without_change" {
        PathBuf::from(if bad { "bad.snap" } else { "good.snap" })
    } else if rule_id == "slop.test_mocks_unit_under_test" {
        PathBuf::from("test_service.py")
    } else if rule_id.starts_with("slop.test_") {
        PathBuf::from(if bad { "bad_test.py" } else { "good_test.py" })
    } else {
        PathBuf::from(file_name)
    };
    let (old_text, files) = match rule_id {
        "slop.test_removed_or_skipped" if bad => (
            Some(source.replace("@pytest.mark.skip\n", "")),
            vec![FileChange {
                path: PathBuf::from("src.py"),
                old_text: Some("def run(value):\n    return value\n".to_owned()),
                new_text: Some("def run(value):\n    return value + value\n".to_owned()),
            }],
        ),
        rule_id if rule_id == "slop.test_snapshot_without_change" && !bad => {
            (Some(source.clone()), Vec::new())
        }
        _ => (None, Vec::new()),
    };
    let mut files = files;
    files.push(FileChange {
        path: relative,
        old_text,
        new_text: Some(source),
    });
    Registry::default().run(
        &Batch { files },
        &Thresholds::default(),
        &ProjectManifest::default(),
    )
}

fn has_prefix(path: &Path, prefix: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(prefix))
}
