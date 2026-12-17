use super::*;
use crate::model::Metadata;
use crate::payload::{ArtifactPayload, DocBlock, DocPayload, TextFormat, TextPayload};
use crate::test_support::store;
use crate::validate::MAX_TEXT_BYTES;
use tempfile::tempdir;

fn text(format: TextFormat, body: &str) -> TextPayload {
    TextPayload {
        format,
        language: None,
        text: body.to_owned(),
    }
}

#[test]
fn creates_saves_lists_and_reads_text_versions() {
    let store = store();
    let created = store
        .create_text(
            "Notes",
            text(TextFormat::Document, "first"),
            Some("project".into()),
            Some("session".into()),
            "agent",
            Some("initial"),
        )
        .unwrap();
    let saved = store
        .save_text(&created.id, 1, "second".into(), "you", Some("edited"))
        .unwrap();

    assert_eq!(created.revision, 1);
    assert_eq!(saved.revision, 2);
    assert_eq!(
        store.text_at_revision(&created.id, 1).unwrap().text,
        "first"
    );
    let versions = store.text_versions(&created.id).unwrap();
    assert_eq!(versions[0].number, 2);
    assert_eq!(versions[0].author, "you");
    assert_eq!(versions[0].note.as_deref(), Some("edited"));
    assert_eq!(versions[0].bytes, 6);
    assert_eq!(versions[1].author, "agent");
}

#[test]
fn stale_text_save_does_not_change_the_body() {
    let store = store();
    let created = store
        .create_text(
            "Notes",
            text(TextFormat::Code, "one"),
            None,
            None,
            "agent",
            None,
        )
        .unwrap();
    store
        .save_text(&created.id, 1, "two".into(), "you", None)
        .unwrap();

    assert!(matches!(
        store.save_text(&created.id, 1, "three".into(), "agent", None),
        Err(ArtifactError::Conflict {
            expected: 1,
            current: 2
        })
    ));
    assert_eq!(
        store.get(&created.id).unwrap().payload,
        ArtifactPayload::Text(text(TextFormat::Code, "two"))
    );
}

#[test]
fn restore_adds_a_new_revision_and_keeps_history() {
    let store = store();
    let created = store
        .create_text(
            "Notes",
            text(TextFormat::Document, "first"),
            None,
            None,
            "agent",
            None,
        )
        .unwrap();
    let second = store
        .save_text(&created.id, 1, "second".into(), "you", None)
        .unwrap();
    let restored = store.restore_text(&created.id, 1, second.revision).unwrap();

    assert_eq!(restored.revision, 3);
    assert_eq!(
        store.text_at_revision(&created.id, 3).unwrap().text,
        "first"
    );
    let versions = store.text_versions(&created.id).unwrap();
    assert_eq!(versions.len(), 3);
    assert_eq!(versions[0].author, "restore");
    assert_eq!(versions[0].note.as_deref(), Some("Restored version 1"));
}

#[test]
fn text_history_keeps_fifty_revisions() {
    let store = store();
    let created = store
        .create_text(
            "Notes",
            text(TextFormat::Document, "one"),
            None,
            None,
            "agent",
            None,
        )
        .unwrap();
    let mut revision = created.revision;
    for number in 2..=51 {
        revision = store
            .save_text(&created.id, revision, number.to_string(), "agent", None)
            .unwrap()
            .revision;
    }

    let versions = store.text_versions(&created.id).unwrap();
    assert_eq!(versions.len(), 50);
    assert_eq!(versions.last().unwrap().number, 2);
}

#[test]
fn text_history_is_bounded_by_snapshot_bytes_and_keeps_newest_two() {
    let store = store();
    let created = store
        .create_text(
            "Notes",
            text(TextFormat::Document, "one"),
            None,
            None,
            "agent",
            None,
        )
        .unwrap();
    let mut revision = created.revision;
    for number in 2..=21 {
        revision = store
            .save_text(
                &created.id,
                revision,
                format!("{number}:{}", "a".repeat(3 * 1024 * 1024)),
                "agent",
                None,
            )
            .unwrap()
            .revision;
    }

    let history = store.revisions(&created.id).unwrap();
    let snapshot_bytes: u64 = store
        .text_versions(&created.id)
        .unwrap()
        .iter()
        .map(|item| item.bytes)
        .sum();
    assert!(history.len() <= 6);
    assert!(snapshot_bytes <= 16 * 1024 * 1024);
    assert_eq!(history[history.len() - 1].number, 21);
    assert_eq!(history[history.len() - 2].number, 20);
}

#[test]
fn restoring_a_retained_text_version_still_works_after_pruning() {
    let store = store();
    let created = store
        .create_text(
            "Notes",
            text(TextFormat::Document, "one"),
            None,
            None,
            "agent",
            None,
        )
        .unwrap();
    let mut revision = created.revision;
    for number in 2..=10 {
        revision = store
            .save_text(&created.id, revision, number.to_string(), "agent", None)
            .unwrap()
            .revision;
    }
    let retained = store
        .text_versions(&created.id)
        .unwrap()
        .last()
        .unwrap()
        .number;

    let restored = store.restore_text(&created.id, retained, revision).unwrap();

    assert_eq!(restored.revision, 11);
    assert_eq!(
        restored.payload,
        ArtifactPayload::Text(text(TextFormat::Document, "one"))
    );
}

#[test]
fn renaming_text_changes_only_metadata() {
    let store = store();
    let created = store
        .create_text(
            "Notes",
            text(TextFormat::Document, "body"),
            None,
            None,
            "agent",
            None,
        )
        .unwrap();
    let saved = store
        .save_text(&created.id, created.revision, "edited".into(), "you", None)
        .unwrap();
    let history = store.revisions(&created.id).unwrap();

    let renamed = store
        .rename(&created.id, saved.revision, "Renamed")
        .unwrap();

    assert_eq!(renamed.revision, saved.revision);
    assert_eq!(renamed.metadata.title, "Renamed");
    assert_eq!(renamed.payload, saved.payload);
    assert_eq!(renamed.history, history);
    assert!(matches!(
        store.rename(&created.id, saved.revision - 1, "Stale"),
        Err(ArtifactError::Conflict { .. })
    ));
    assert!(matches!(
        store.rename(&created.id, saved.revision, "   "),
        Err(ArtifactError::Invalid(message)) if message == "The title is empty."
    ));
}

#[test]
fn text_validation_rejects_large_and_empty_bodies() {
    let store = store();
    let oversized = store.create_text(
        "Large",
        text(TextFormat::Document, &"a".repeat(MAX_TEXT_BYTES + 1)),
        None,
        None,
        "agent",
        None,
    );
    assert!(matches!(
        oversized,
        Err(ArtifactError::Invalid(message))
            if message == format!("The body is too large: {} bytes, the limit is 5242880.", MAX_TEXT_BYTES + 1)
    ));
    assert!(matches!(
        store.create_text("Empty", text(TextFormat::Document, ""), None, None, "agent", None),
        Err(ArtifactError::Invalid(message)) if message == "The body is empty."
    ));
}

#[test]
fn text_body_at_five_mib_is_accepted_and_one_byte_more_is_rejected() {
    let store = store();
    let body = "a".repeat(MAX_TEXT_BYTES);
    let created = store.create_text(
        "Five MiB",
        text(TextFormat::Document, &body),
        None,
        None,
        "agent",
        None,
    );
    assert!(created.is_ok());
    assert!(matches!(
        store.create_text(
            "Too large",
            text(TextFormat::Document, &format!("{body}a")),
            None,
            None,
            "agent",
            None,
        ),
        Err(ArtifactError::Invalid(message))
            if message == "The body is too large: 5242881 bytes, the limit is 5242880."
    ));
}

#[test]
fn text_validation_rejects_unsafe_svg_and_unmarked_web_pages() {
    let store = store();
    assert!(
        store
            .create_text(
                "Image",
                text(TextFormat::Image, "<rect />"),
                None,
                None,
                "agent",
                None,
            )
            .is_err()
    );
    assert!(
        store
            .create_text(
                "Image",
                text(TextFormat::Image, "<svg><SCRIPT /></svg>"),
                None,
                None,
                "agent",
                None,
            )
            .is_err()
    );
    assert!(
        store
            .create_text(
                "Page",
                text(TextFormat::WebPage, "plain text"),
                None,
                None,
                "agent",
                None,
            )
            .is_err()
    );
}

#[test]
fn text_validation_accepts_an_xml_declaration_before_the_svg() {
    let store = store();
    for body in [
        "<?xml version=\"1.0\"?>\n<svg viewBox=\"0 0 1 1\" />",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><svg viewBox=\"0 0 1 1\" />",
    ] {
        assert!(
            store
                .create_text(
                    "Image",
                    text(TextFormat::Image, body),
                    None,
                    None,
                    "agent",
                    None
                )
                .is_ok(),
            "{body}"
        );
    }
    assert!(
        store
            .create_text(
                "Image",
                text(TextFormat::Image, "<?xml version=\"1.0\"?><rect />"),
                None,
                None,
                "agent",
                None,
            )
            .is_err()
    );
}

#[test]
fn text_validation_rejects_language_on_non_code() {
    let store = store();
    let mut language = text(TextFormat::Document, "body");
    language.language = Some("markdown".into());
    assert!(
        store
            .create_text("Language", language, None, None, "agent", None)
            .is_err()
    );
}

#[test]
fn table_validation_handles_quotes_and_ragged_rows() {
    let store = store();
    let valid = store.create_text(
        "Table",
        text(TextFormat::Table, "name,quote\n\"a,b\",\"say \"\"hi\"\"\""),
        None,
        None,
        "agent",
        None,
    );
    assert!(valid.is_ok());
    assert!(
        store
            .create_text(
                "Table",
                text(TextFormat::Table, "a,b\n1"),
                None,
                None,
                "agent",
                None
            )
            .is_err()
    );
}

#[test]
fn text_format_cannot_change_on_save() {
    let store = store();
    let created = store
        .create_text(
            "Notes",
            text(TextFormat::Document, "one"),
            None,
            None,
            "agent",
            None,
        )
        .unwrap();
    let metadata = Metadata {
        title: "Notes".into(),
        ..Metadata::default()
    };
    let changed = store.save(
        &created.id,
        1,
        metadata,
        ArtifactPayload::Text(text(TextFormat::Code, "two")),
    );
    assert!(
        matches!(changed, Err(ArtifactError::Invalid(message)) if message == "The text format cannot change.")
    );
}

#[test]
fn revision_index_rows_load_with_default_attribution() {
    let directory = tempdir().unwrap();
    let store = ArtifactStore::open(directory.path()).unwrap();
    let created = store
        .create(
            ArtifactKind::Docs,
            Metadata {
                title: "Old".into(),
                ..Metadata::default()
            },
            ArtifactPayload::Docs(DocPayload {
                blocks: vec![DocBlock::Paragraph {
                    text: "body".into(),
                }],
            }),
        )
        .unwrap();
    drop(store);
    let path = directory
        .path()
        .join("items")
        .join(created.id.as_str())
        .join("meta.json");
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let revision = &mut json["history"][0];
    revision.as_object_mut().unwrap().remove("author");
    revision.as_object_mut().unwrap().remove("note");
    std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();

    let reopened = ArtifactStore::open(directory.path()).unwrap();
    let revision = &reopened.revisions(&created.id).unwrap()[0];
    assert_eq!(revision.author, "");
    assert_eq!(revision.note, None);
}

#[test]
fn text_exports_match_their_formats() {
    let store = store();
    let cases = [
        (TextFormat::Document, "md", ExportFormat::Markdown),
        (TextFormat::WebPage, "html", ExportFormat::Html),
        (TextFormat::Image, "svg", ExportFormat::Svg),
        (TextFormat::Table, "csv", ExportFormat::Csv),
        (TextFormat::Code, "txt", ExportFormat::Text),
    ];
    for (format, body, export_format) in cases {
        let body = match format {
            TextFormat::WebPage => "<p>body</p>",
            TextFormat::Image => "<svg />",
            TextFormat::Table => "a,b\n1,2",
            _ => body,
        };
        let artifact = store
            .create_text(body, text(format, body), None, None, "agent", None)
            .unwrap();
        assert_eq!(export(&artifact, export_format).unwrap(), body.as_bytes());
    }
    let document = store
        .create_text(
            "Document",
            text(TextFormat::Document, "body"),
            None,
            None,
            "agent",
            None,
        )
        .unwrap();
    assert!(export(&document, ExportFormat::Svg).is_err());
}

#[test]
fn a_slide_deck_is_stored_and_exports_as_markdown_only() {
    let store = store();
    let body = "# One\n\n- a\n\n---\n\n# Two\n\n- b";
    let deck = store
        .create_text(
            "Deck",
            text(TextFormat::Slides, body),
            None,
            None,
            "agent",
            None,
        )
        .unwrap();

    assert_eq!(
        export(&deck, ExportFormat::Markdown).unwrap(),
        body.as_bytes()
    );
    assert!(export(&deck, ExportFormat::Html).is_err());
    assert!(export(&deck, ExportFormat::Csv).is_err());
}

#[test]
fn a_slide_deck_needs_at_least_one_slide() {
    let store = store();
    for body in ["", "---", "\n---\n\n---\n"] {
        let result = store.create_text(
            "Deck",
            text(TextFormat::Slides, body),
            None,
            None,
            "agent",
            None,
        );
        assert!(
            matches!(
                &result,
                Err(ArtifactError::Invalid(message)) if message == "A deck needs at least one slide."
            ),
            "{body:?}: {result:?}"
        );
    }
}

#[test]
fn a_slide_deck_has_at_most_one_hundred_slides() {
    let store = store();
    let deck = |count: usize| {
        (1..=count)
            .map(|number| format!("# Slide {number}"))
            .collect::<Vec<_>>()
            .join("\n---\n")
    };

    assert!(
        store
            .create_text(
                "Hundred",
                text(TextFormat::Slides, &deck(100)),
                None,
                None,
                "agent",
                None
            )
            .is_ok()
    );
    assert!(matches!(
        store.create_text("Many", text(TextFormat::Slides, &deck(101)), None, None, "agent", None),
        Err(ArtifactError::Invalid(message)) if message == "A deck has at most 100 slides."
    ));
}

#[test]
fn text_list_and_search_include_format_and_body() {
    let store = store();
    let artifact = store
        .create_text(
            "Title",
            text(TextFormat::Code, "needle"),
            None,
            None,
            "agent",
            None,
        )
        .unwrap();
    assert_eq!(store.list(None).unwrap()[0].format, Some(TextFormat::Code));
    assert_eq!(store.list(Some(ArtifactKind::Text)).unwrap().len(), 1);
    assert_eq!(store.search("needle").unwrap()[0].id, artifact.id);
}
