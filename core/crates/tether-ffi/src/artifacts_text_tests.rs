use super::*;

#[test]
fn text_runtime_round_trips_versions_restore_and_conflicts() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();
    let created = runtime
        .create_text(
            "Notes".into(),
            ArtifactFormatView::Document,
            None,
            "first".into(),
            Some("project".into()),
            Some("session".into()),
            "agent".into(),
        )
        .unwrap();
    let saved = runtime
        .save_text(
            created.id.clone(),
            created.version,
            "second".into(),
            "you".into(),
            Some("edited".into()),
        )
        .unwrap();

    assert_eq!(created.version, 1);
    assert_eq!(saved.version, 2);
    assert_eq!(saved.source_project_id.as_deref(), Some("project"));
    assert_eq!(
        runtime
            .get_text_version(created.id.clone(), 1)
            .unwrap()
            .text,
        "first"
    );
    let versions = runtime.text_versions(created.id.clone()).unwrap();
    assert_eq!(versions[0].number, 2);
    assert_eq!(versions[0].author, "you");
    assert_eq!(versions[0].note.as_deref(), Some("edited"));

    assert!(matches!(
        runtime.save_text(created.id.clone(), 1, "stale".into(), "agent".into(), None),
        Err(ArtifactRuntimeError::Conflict)
    ));
    let restored = runtime
        .restore_text_version(created.id, 1, saved.version)
        .unwrap();
    assert_eq!(restored.version, 3);
    assert_eq!(restored.text, "first");
    assert_eq!(
        runtime.text_versions(restored.id).unwrap()[0].author,
        "restore"
    );
}

#[test]
fn text_runtime_rejects_unknown_authors_and_wrong_kinds() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();
    assert!(matches!(
        runtime.create_text(
            "Notes".into(),
            ArtifactFormatView::Document,
            None,
            "body".into(),
            None,
            None,
            "someone".into(),
        ),
        Err(ArtifactRuntimeError::Invalid)
    ));
    let old = runtime
        .create(
            "docs".into(),
            "Old".into(),
            r#"{"type":"docs","content":{"blocks":[{"kind":"paragraph","text":"body"}]}}"#.into(),
            None,
            None,
        )
        .unwrap();
    assert!(matches!(
        runtime.get_text(old.id),
        Err(ArtifactRuntimeError::Invalid)
    ));
}

#[test]
fn text_runtime_list_carries_kind_and_format() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();
    let created = runtime
        .create_text(
            "Code".into(),
            ArtifactFormatView::Code,
            Some("rust".into()),
            "needle".into(),
            None,
            None,
            "agent".into(),
        )
        .unwrap();
    let rows = runtime.list(None, Some("text".into())).unwrap();
    assert_eq!(rows[0].id, created.id);
    assert_eq!(rows[0].kind, "text");
    assert_eq!(rows[0].format, Some(ArtifactFormatView::Code));
    assert_eq!(runtime.list(Some("needle".into()), None).unwrap().len(), 1);
}
