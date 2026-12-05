use std::path::PathBuf;
use std::sync::Arc;

use tether_store::Store;

use super::{QualityRuntime, QualityRuntimeError};

struct QualityFixture {
    _directory: tempfile::TempDir,
    runtime: Arc<QualityRuntime>,
    project_id: String,
    root: PathBuf,
    database: PathBuf,
}

impl QualityFixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().expect("fixture directory");
        let database = directory.path().join("tether.db");
        let workspace = directory.path().join("workspaces");
        let mut store = Store::open(&database).expect("store");
        let project = store.create_project("quality fixture", 1).expect("project");
        let root = workspace.join(&project.path);
        std::fs::create_dir_all(&root).expect("workspace");
        let runtime = QualityRuntime::new(
            database.to_str().expect("database path"),
            workspace.to_str().expect("workspace path"),
        )
        .expect("runtime");
        Self {
            _directory: directory,
            runtime,
            project_id: project.id.to_string(),
            root,
            database,
        }
    }

    fn config_path(&self) -> PathBuf {
        self.root.join(".tether/config.toml")
    }
}

#[test]
fn project_threshold_changes_are_visible_without_restart() {
    let fixture = QualityFixture::new();

    fixture
        .runtime
        .set_project_threshold(&fixture.project_id, "file_lines", Some(123))
        .expect("set threshold");

    let view = fixture
        .runtime
        .effective_quality(&fixture.project_id)
        .expect("quality");
    let threshold = view
        .thresholds
        .iter()
        .find(|threshold| threshold.key == "file_lines")
        .expect("file threshold");
    assert_eq!(threshold.value, "123");
    assert_eq!(threshold.origin, "project");
}

#[test]
fn setting_a_project_threshold_twice_replaces_one_line() {
    let fixture = QualityFixture::new();

    fixture
        .runtime
        .set_project_threshold(&fixture.project_id, "file_lines", Some(123))
        .expect("first set");
    fixture
        .runtime
        .set_project_threshold(&fixture.project_id, "file_lines", Some(456))
        .expect("second set");

    let text = std::fs::read_to_string(fixture.config_path()).expect("config");
    assert_eq!(text.matches("file_lines").count(), 1);
    assert!(text.contains("file_lines = 456"));
}

#[test]
fn removing_a_project_threshold_restores_the_default() {
    let fixture = QualityFixture::new();
    fixture
        .runtime
        .set_project_threshold(&fixture.project_id, "file_lines", Some(123))
        .expect("set threshold");

    fixture
        .runtime
        .set_project_threshold(&fixture.project_id, "file_lines", None)
        .expect("remove threshold");

    let view = fixture
        .runtime
        .effective_quality(&fixture.project_id)
        .expect("quality");
    let threshold = view
        .thresholds
        .iter()
        .find(|threshold| threshold.key == "file_lines")
        .expect("file threshold");
    assert_eq!(threshold.value, "400");
    assert_eq!(threshold.origin, "built_in");
    assert!(
        !std::fs::read_to_string(fixture.config_path())
            .expect("config")
            .contains("file_lines")
    );
}

#[test]
fn threshold_edit_preserves_comments_and_other_tables() {
    let fixture = QualityFixture::new();
    let original = "# before\n[quality]\n# keep this\nfile_lines=100 # keep tail\n\n[other]\nvalue = \"same\"\n";
    std::fs::create_dir_all(fixture.root.join(".tether")).expect("config directory");
    std::fs::write(fixture.config_path(), original).expect("config");

    fixture
        .runtime
        .set_project_threshold(&fixture.project_id, "file_lines", Some(200))
        .expect("set threshold");

    let updated = std::fs::read_to_string(fixture.config_path()).expect("config");
    assert_eq!(
        updated,
        "# before\n[quality]\n# keep this\nfile_lines = 200 # keep tail\n\n[other]\nvalue = \"same\"\n"
    );
}

#[test]
fn invalid_threshold_values_leave_the_file_unchanged() {
    let fixture = QualityFixture::new();
    std::fs::create_dir_all(fixture.root.join(".tether")).expect("config directory");
    std::fs::write(fixture.config_path(), "[quality]\nfile_lines = 100\n").expect("config");
    let original = std::fs::read(fixture.config_path()).expect("original");

    for (key, value) in [
        ("file_lines", Some(0)),
        ("file_lines", Some(10_001)),
        ("unknown", Some(10)),
    ] {
        assert!(matches!(
            fixture
                .runtime
                .set_project_threshold(&fixture.project_id, key, value),
            Err(QualityRuntimeError::InvalidValue { .. })
        ));
        assert_eq!(
            std::fs::read(fixture.config_path()).expect("config"),
            original
        );
    }
}

#[test]
fn threshold_edit_keeps_crlf_line_endings() {
    let fixture = QualityFixture::new();
    std::fs::create_dir_all(fixture.root.join(".tether")).expect("config directory");
    std::fs::write(
        fixture.config_path(),
        b"[quality]\r\nfile_lines = 100\r\n[other]\r\nvalue = 1\r\n",
    )
    .expect("config");

    fixture
        .runtime
        .set_project_threshold(&fixture.project_id, "file_lines", Some(200))
        .expect("set threshold");

    let updated = std::fs::read(fixture.config_path()).expect("config");
    assert_eq!(
        updated,
        b"[quality]\r\nfile_lines = 200\r\n[other]\r\nvalue = 1\r\n"
    );
}

#[test]
fn threshold_edit_handles_a_file_without_a_final_newline() {
    let fixture = QualityFixture::new();
    std::fs::create_dir_all(fixture.root.join(".tether")).expect("config directory");
    std::fs::write(fixture.config_path(), "[quality]\nfile_lines=100").expect("config");

    fixture
        .runtime
        .set_project_threshold(&fixture.project_id, "file_lines", Some(200))
        .expect("set threshold");

    assert_eq!(
        std::fs::read_to_string(fixture.config_path()).expect("config"),
        "[quality]\nfile_lines = 200"
    );
}

#[test]
fn unsupported_quality_table_forms_leave_the_file_unchanged() {
    let fixture = QualityFixture::new();
    std::fs::create_dir_all(fixture.root.join(".tether")).expect("config directory");
    for text in [
        "[quality.limits]\nfile_lines = 100\n",
        "quality = { file_lines = 100 }\n",
    ] {
        std::fs::write(fixture.config_path(), text).expect("config");
        let original = std::fs::read(fixture.config_path()).expect("original");
        assert!(matches!(
            fixture
                .runtime
                .set_project_threshold(&fixture.project_id, "file_lines", Some(200)),
            Err(QualityRuntimeError::Unavailable)
        ));
        assert_eq!(
            std::fs::read(fixture.config_path()).expect("config"),
            original
        );
    }
}

#[test]
fn setting_a_threshold_creates_a_missing_config_file() {
    let fixture = QualityFixture::new();

    fixture
        .runtime
        .set_project_threshold(&fixture.project_id, "nesting", Some(4))
        .expect("set threshold");

    assert_eq!(
        std::fs::read_to_string(fixture.config_path()).expect("config"),
        "[quality]\nnesting = 4\n"
    );
}

#[test]
fn effective_quality_reports_when_the_gate_is_disabled() {
    let fixture = QualityFixture::new();
    std::fs::create_dir_all(fixture.root.join(".tether")).expect("config directory");
    std::fs::write(fixture.config_path(), "[quality]\nenabled = false\n").expect("config");

    let view = fixture
        .runtime
        .effective_quality(&fixture.project_id)
        .expect("quality");

    assert!(!view.enabled);
}

#[test]
fn global_threshold_is_used_when_the_project_has_no_value() {
    let fixture = QualityFixture::new();
    let global = fixture
        .database
        .parent()
        .expect("database folder")
        .join("config/global.toml");
    std::fs::create_dir_all(global.parent().expect("global folder")).expect("config directory");
    std::fs::write(&global, "[quality]\nfile_lines = 321\n").expect("global config");

    let view = fixture
        .runtime
        .effective_quality(&fixture.project_id)
        .expect("quality");
    let threshold = view
        .thresholds
        .iter()
        .find(|threshold| threshold.key == "file_lines")
        .expect("file threshold");
    assert_eq!(threshold.value, "321");
    assert_eq!(threshold.origin, "global");
}

#[test]
fn unknown_project_is_rejected_when_setting_a_threshold() {
    let fixture = QualityFixture::new();

    assert!(matches!(
        fixture
            .runtime
            .set_project_threshold("missing", "file_lines", Some(100)),
        Err(QualityRuntimeError::NotFound)
    ));
}

#[cfg(unix)]
#[test]
fn threshold_edit_rejects_a_linked_config_directory() {
    use std::os::unix::fs::symlink;

    let fixture = QualityFixture::new();
    let outside = fixture
        .root
        .parent()
        .expect("workspace root")
        .join("outside");
    std::fs::create_dir(&outside).expect("outside directory");
    let target = outside.join("config.toml");
    std::fs::write(&target, "[quality]\nfile_lines = 100\n").expect("outside config");
    symlink(&outside, fixture.root.join(".tether")).expect("directory link");

    assert!(matches!(
        fixture
            .runtime
            .set_project_threshold(&fixture.project_id, "file_lines", Some(200)),
        Err(QualityRuntimeError::Unavailable)
    ));
    assert_eq!(
        std::fs::read_to_string(&target).expect("outside config"),
        "[quality]\nfile_lines = 100\n"
    );
}

#[cfg(unix)]
#[test]
fn threshold_edit_rejects_a_linked_config_file() {
    use std::os::unix::fs::symlink;

    let fixture = QualityFixture::new();
    let outside = fixture
        .root
        .parent()
        .expect("workspace root")
        .join("outside.toml");
    std::fs::write(&outside, "[quality]\nfile_lines = 100\n").expect("outside config");
    std::fs::create_dir(fixture.root.join(".tether")).expect("config directory");
    symlink(&outside, fixture.config_path()).expect("config link");

    assert!(matches!(
        fixture
            .runtime
            .set_project_threshold(&fixture.project_id, "file_lines", Some(200)),
        Err(QualityRuntimeError::Unavailable)
    ));
    assert_eq!(
        std::fs::read_to_string(&outside).expect("outside config"),
        "[quality]\nfile_lines = 100\n"
    );
}
