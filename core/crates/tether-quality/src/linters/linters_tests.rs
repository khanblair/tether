use super::{LinterCommand, LinterOutput, LinterRunner, LinterSuite, LinterTool};
use std::fs;
use std::path::Path;

#[cfg(unix)]
fn create_tool(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;

    fs::write(path, "").unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(not(unix))]
fn create_tool(path: &Path) {
    fs::write(path, "").unwrap();
}

struct RejectProbe;

impl LinterRunner for RejectProbe {
    fn run(&self, _: &LinterCommand, _: &Path) -> Result<LinterOutput, String> {
        Err("probe should not run".to_owned())
    }
}

#[test]
fn available_uses_path_without_spawning_probe() {
    let dir = tempfile::tempdir().unwrap();
    let tool = dir.path().join("cargo");
    #[cfg(unix)]
    create_tool(&tool, 0o755);
    #[cfg(not(unix))]
    create_tool(&tool);
    let suite = LinterSuite::with_path(dir.path().to_str().unwrap());
    assert!(suite.available(LinterTool::Clippy, Path::new("."), &RejectProbe));
}

#[cfg(unix)]
#[test]
fn path_lookup_finds_executable_file() {
    let dir = tempfile::tempdir().unwrap();
    let tool = dir.path().join("fakelint");
    create_tool(&tool, 0o755);
    assert_eq!(
        super::find_on_path("fakelint", dir.path().to_str().unwrap()),
        Some(tool)
    );
}

#[cfg(unix)]
#[test]
fn path_lookup_rejects_file_without_execute_bit() {
    let dir = tempfile::tempdir().unwrap();
    create_tool(&dir.path().join("fakelint"), 0o644);
    assert_eq!(
        super::find_on_path("fakelint", dir.path().to_str().unwrap()),
        None
    );
}

#[test]
fn path_lookup_rejects_missing_tool() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        super::find_on_path("fakelint", dir.path().to_str().unwrap()),
        None
    );
}

#[cfg(unix)]
#[test]
fn path_lookup_returns_first_executable_entry() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("first");
    let second = dir.path().join("second");
    fs::create_dir(&first).unwrap();
    fs::create_dir(&second).unwrap();
    create_tool(&first.join("fakelint"), 0o755);
    create_tool(&second.join("fakelint"), 0o755);
    let path = std::env::join_paths([&first, &second]).unwrap();
    assert_eq!(
        super::find_on_path("fakelint", path.to_str().unwrap()),
        Some(first.join("fakelint"))
    );
}

#[test]
fn path_lookup_rejects_empty_path() {
    assert_eq!(super::find_on_path("fakelint", ""), None);
}

#[cfg(unix)]
#[test]
fn path_lookup_checks_tool_with_separator_directly() {
    let dir = tempfile::tempdir().unwrap();
    let tool = dir.path().join("fakelint");
    create_tool(&tool, 0o755);
    assert_eq!(super::find_on_path(tool.to_str().unwrap(), ""), Some(tool));
}

#[test]
fn invalid_utf8_cap_uses_one_bounded_validation() {
    let output = super::cap_output(vec![0xff; super::MAX_LINTER_OUTPUT_BYTES + 1_048_576]);
    assert_eq!(output.len(), 0);
}

#[test]
fn oversized_output_is_cut_to_the_cap() {
    let output = super::cap_output(vec![b'x'; super::MAX_LINTER_OUTPUT_BYTES + 1]);
    assert_eq!(output.len(), super::MAX_LINTER_OUTPUT_BYTES);
}
