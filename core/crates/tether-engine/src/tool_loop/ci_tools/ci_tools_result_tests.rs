use tether_ci::CiFailure;

#[test]
fn ci_result_types_can_render_failure_lines_without_secret_fields() {
    let failure = CiFailure {
        framework: "pytest".into(),
        test_name: Some("test_auth".into()),
        file: Some("tests/test_api.py".into()),
        line: Some(14),
        column: None,
        message: "expected 200".into(),
        excerpt: "expected 200".into(),
    };
    assert_eq!(failure.file.as_deref(), Some("tests/test_api.py"));
    assert!(!format!("{failure:?}").contains("authorization"));
}
