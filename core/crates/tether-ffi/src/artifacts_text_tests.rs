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
fn text_runtime_rename_preserves_version_history_and_conflicts_when_stale() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();
    let created = runtime
        .create_text(
            "Notes".into(),
            ArtifactFormatView::Document,
            None,
            "first".into(),
            None,
            None,
            "agent".into(),
        )
        .unwrap();
    let saved = runtime
        .save_text(
            created.id.clone(),
            created.version,
            "second".into(),
            "you".into(),
            None,
        )
        .unwrap();
    let before = runtime.text_versions(created.id.clone()).unwrap();

    let renamed = runtime
        .rename_text(created.id.clone(), saved.version, "Renamed".into())
        .unwrap();

    assert_eq!(renamed.version, saved.version);
    assert_eq!(renamed.title, "Renamed");
    let after = runtime.text_versions(created.id.clone()).unwrap();
    assert_eq!(after.len(), before.len());
    assert_eq!(after[0].number, before[0].number);
    assert_eq!(after[1].number, before[1].number);
    assert!(matches!(
        runtime.rename_text(created.id.clone(), saved.version - 1, "Stale".into()),
        Err(ArtifactRuntimeError::Conflict)
    ));
    assert!(matches!(
        runtime.rename_text(created.id, saved.version, "   ".into()),
        Err(ArtifactRuntimeError::Invalid { reason }) if reason == "The title is empty."
    ));
}

#[test]
fn text_runtime_save_reports_oversize_body_reason() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();
    let document = runtime
        .create_text(
            "Document".into(),
            ArtifactFormatView::Document,
            None,
            "body".into(),
            None,
            None,
            "agent".into(),
        )
        .unwrap();

    let error = runtime.save_text(
        document.id,
        1,
        "a".repeat(5 * 1024 * 1024 + 1),
        "agent".into(),
        None,
    );

    assert!(matches!(
        error,
        Err(ArtifactRuntimeError::Invalid { reason }) if !reason.is_empty()
    ));
}

#[test]
fn text_runtime_save_reports_svg_script_reason() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();
    let image = runtime
        .create_text(
            "Image".into(),
            ArtifactFormatView::Image,
            None,
            "<svg />".into(),
            None,
            None,
            "agent".into(),
        )
        .unwrap();

    let error = runtime.save_text(
        image.id,
        1,
        "<svg><script /></svg>".into(),
        "agent".into(),
        None,
    );

    assert!(matches!(
        error,
        Err(ArtifactRuntimeError::Invalid { reason }) if !reason.is_empty()
    ));
}

#[test]
fn text_runtime_save_accepts_uneven_table_rows() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();
    let table = runtime
        .create_text(
            "Table".into(),
            ArtifactFormatView::Table,
            None,
            "a,b\n1,2".into(),
            None,
            None,
            "agent".into(),
        )
        .unwrap();

    let error = runtime.save_text(table.id, 1, "a,b\n1".into(), "agent".into(), None);

    assert!(error.is_ok());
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
        Err(ArtifactRuntimeError::Invalid { .. })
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
        Err(ArtifactRuntimeError::Invalid { .. })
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

#[test]
fn text_runtime_stores_a_slide_deck_with_its_format() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();
    let created = runtime
        .create_text(
            "Deck".into(),
            ArtifactFormatView::Slides,
            None,
            "# One\n\n---\n\n# Two".into(),
            None,
            None,
            "agent".into(),
        )
        .unwrap();

    assert_eq!(created.format, ArtifactFormatView::Slides);
    let rows = runtime.list(None, Some("text".into())).unwrap();
    assert_eq!(rows[0].format, Some(ArtifactFormatView::Slides));
    assert_eq!(
        runtime.get_text(created.id).unwrap().format,
        ArtifactFormatView::Slides
    );
}

#[test]
fn text_runtime_exports_the_shown_document_body_as_docx() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();

    let bytes = runtime
        .export_body(
            "Shown".into(),
            ArtifactFormatView::Document,
            "# shown".into(),
            "docx".into(),
        )
        .unwrap();

    assert!(bytes.starts_with(b"PK"));
    assert_eq!(parse_format("docx").unwrap(), ExportFormat::Docx);
    assert!(matches!(
        parse_format("unknown"),
        Err(ArtifactRuntimeError::Invalid { .. })
    ));
}

#[test]
fn text_runtime_exports_slides_as_pptx_and_parses_the_extension() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();

    let bytes = runtime
        .export_body(
            "Shown".into(),
            ArtifactFormatView::Slides,
            "# shown".into(),
            "pptx".into(),
        )
        .unwrap();

    assert!(bytes.starts_with(b"PK"));
    assert_eq!(parse_format("pptx").unwrap(), ExportFormat::Pptx);
}

#[test]
fn text_runtime_exports_a_table_as_xlsx() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();

    let bytes = runtime
        .export_body(
            "Shown".into(),
            ArtifactFormatView::Table,
            "Name,Qty\nTea,12.5".into(),
            "xlsx".into(),
        )
        .unwrap();

    assert!(bytes.starts_with(b"PK"));
    assert_eq!(parse_format("xlsx").unwrap(), ExportFormat::Xlsx);
}

#[test]
fn text_runtime_rejects_an_empty_slide_deck() {
    let directory = tempfile::tempdir().unwrap();
    let runtime = ArtifactRuntime::new(directory.path().to_str().unwrap()).unwrap();
    let result = runtime.create_text(
        "Deck".into(),
        ArtifactFormatView::Slides,
        None,
        "---".into(),
        None,
        None,
        "agent".into(),
    );

    assert!(result.is_err());
}
