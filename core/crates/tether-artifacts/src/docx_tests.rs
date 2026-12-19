use std::io::{Cursor, Read};

use super::*;
use crate::export_text_body;
use crate::test_support::store;
use zip::ZipArchive;

fn package(text: &str) -> ZipArchive<Cursor<Vec<u8>>> {
    let bytes =
        export_text_body("Title", TextFormat::Document, text, ExportFormat::Docx).expect("docx");
    ZipArchive::new(Cursor::new(bytes)).expect("zip")
}

fn part(archive: &mut ZipArchive<Cursor<Vec<u8>>>, name: &str) -> String {
    let mut file = archive.by_name(name).expect("part");
    let mut text = String::new();
    file.read_to_string(&mut text).expect("xml");
    text
}

#[expect(
    clippy::excessive_nesting,
    reason = "The test helper tracks XML nesting and tag states."
)]
pub(crate) fn xml_is_well_formed(xml: &str) -> bool {
    let mut names = Vec::new();
    let mut index = 0;
    while let Some(relative) = xml[index..].find('<') {
        let start = index + relative;
        let Some(end) = tag_end(xml, start + 1) else {
            return false;
        };
        let tag = &xml[start + 1..end];
        if !tag_is_valid(tag) {
            return false;
        }
        if let Some(closing) = tag.strip_prefix('/') {
            let Some(name) = names.pop() else {
                return false;
            };
            if name != tag_name(closing) {
                return false;
            }
        } else if !tag.starts_with('?') && !tag.starts_with('!') && !tag.trim_end().ends_with('/') {
            names.push(tag_name(tag));
        }
        index = end + 1;
    }
    names.is_empty() && entities_are_valid(xml)
}

fn entities_are_valid(xml: &str) -> bool {
    let mut remainder = xml;
    while let Some(index) = remainder.find('&') {
        remainder = &remainder[index + 1..];
        let named = ["amp;", "lt;", "gt;", "quot;", "apos;"]
            .iter()
            .any(|entity| remainder.starts_with(entity));
        let numeric = remainder
            .strip_prefix('#')
            .and_then(|value| value.find(';').map(|end| &value[..end]))
            .is_some_and(|value| !value.is_empty() && value.chars().all(|c| c.is_ascii_digit()));
        if !named && !numeric {
            return false;
        }
    }
    true
}

fn tag_end(xml: &str, start: usize) -> Option<usize> {
    let mut quoted = false;
    for (offset, character) in xml[start..].char_indices() {
        if character == '"' {
            quoted = !quoted;
        } else if character == '>' && !quoted {
            return Some(start + offset);
        }
    }
    None
}

fn tag_is_valid(tag: &str) -> bool {
    if tag.starts_with('?') || tag.starts_with('!') || tag.starts_with('/') {
        return true;
    }
    let mut quoted = false;
    for character in tag.chars() {
        if character == '"' {
            quoted = !quoted;
        }
    }
    !quoted && attributes_are_quoted(tag)
}

#[expect(
    clippy::excessive_nesting,
    reason = "The test helper scans quoted XML attributes."
)]
fn attributes_are_quoted(tag: &str) -> bool {
    let body = tag.trim_end_matches('/').trim();
    let mut chars = body.chars().peekable();
    while chars
        .peek()
        .is_some_and(|character| !character.is_whitespace())
    {
        chars.next();
    }
    while let Some(character) = chars.next() {
        if character.is_whitespace() {
            continue;
        }
        if character == '/' {
            return true;
        }
        while chars.peek().is_some_and(|item| *item != '=') {
            chars.next();
        }
        if chars.next() != Some('=') || chars.next() != Some('"') {
            return false;
        }
        for character in chars.by_ref() {
            if character == '"' {
                break;
            }
        }
    }
    true
}

fn tag_name(tag: &str) -> &str {
    tag.split_whitespace().next().unwrap_or("")
}

#[test]
fn docx_has_the_required_parts_in_order_and_valid_xml() {
    let mut archive = package("# Heading\n\nbody");
    let names = (0..archive.len())
        .map(|index| {
            archive
                .by_index(index)
                .expect("entry")
                .name()
                .expect("name")
                .into_owned()
        })
        .collect::<Vec<_>>();
    let expected = [
        "[Content_Types].xml",
        "_rels/.rels",
        "word/document.xml",
        "word/styles.xml",
        "word/numbering.xml",
        "word/_rels/document.xml.rels",
        "docProps/core.xml",
        "docProps/app.xml",
    ];

    assert_eq!(names, expected);
    for name in expected {
        assert!(xml_is_well_formed(&part(&mut archive, name)), "{name}");
    }
}

#[test]
fn the_document_links_its_styles_and_numbering_parts() {
    // Word and python-docx find these parts only through a relationship. Without them a heading
    // shows as plain text and a list shows no marker, although the zip is well formed.
    let mut archive = package("# Heading\n\n- item");
    let relationships = part(&mut archive, "word/_rels/document.xml.rels");

    assert!(relationships.contains("relationships/styles\" Target=\"styles.xml\""));
    assert!(relationships.contains("relationships/numbering\" Target=\"numbering.xml\""));
}

#[test]
fn the_package_links_its_core_properties_with_the_package_relationship_type() {
    let mut archive = package("body");
    let relationships = part(&mut archive, "_rels/.rels");

    assert!(relationships.contains(
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties"
    ));
    assert!(relationships.contains("Target=\"docProps/core.xml\""));
}

#[test]
fn headings_use_the_six_word_heading_styles() {
    let mut archive = package("# one\n## two\n### three\n#### four\n##### five\n###### six");
    let document = part(&mut archive, "word/document.xml");

    for level in 1..=6 {
        assert!(document.contains(&format!("w:val=\"Heading{level}\"")));
    }
}

#[test]
fn inline_marks_write_their_run_properties() {
    let mut archive = package("**bold** *italic* ***both*** `code` plain");
    let document = part(&mut archive, "word/document.xml");

    assert!(
        document.contains("<w:b/>")
            && document.contains("<w:i/>")
            && document.contains("<w:rFonts w:ascii=\"Consolas\"")
    );
    assert!(document.contains("<w:shd w:val=\"clear\" w:fill=\"E7E6E6\"/>"));
    assert!(document.contains("<w:r><w:t xml:space=\"preserve\"> plain</w:t>"));
}

#[test]
fn repeated_links_share_relationships_and_external_targets() {
    let mut archive =
        package("[one](https://one.test) [again](https://one.test) [two](https://two.test)");
    let document = part(&mut archive, "word/document.xml");
    let relationships = part(&mut archive, "word/_rels/document.xml.rels");

    assert_eq!(relationships.matches("TargetMode=\"External\"").count(), 2);
    assert_eq!(document.matches("<w:hyperlink").count(), 3);
}

#[test]
fn docx_allows_only_safe_external_link_schemes() {
    let mut archive = package(
        "[http](http://one.test) [https](HTTPS://two.test) [mail](mailto:one@test) [file](file:///etc/passwd) [script](javascript:alert(1)) [data](data:text/plain,x) [unc](\\\\server\\share) [relative](docs/readme) [empty]()",
    );
    let document = part(&mut archive, "word/document.xml");
    let relationships = part(&mut archive, "word/_rels/document.xml.rels");

    assert_eq!(relationships.matches("TargetMode=\"External\"").count(), 3);
    assert_eq!(document.matches("<w:hyperlink").count(), 3);
    for label in ["file", "script", "data", "unc", "relative", "empty"] {
        assert!(document.contains(label));
    }
}

#[test]
fn every_list_has_its_own_numbering_so_a_new_list_starts_at_one() {
    // A shared abstract numbering with a start override still continues the count in some
    // renderers (Quick Look showed 4 and 5 for a second list), so each list gets its own.
    let mut archive = package("1. first\n2. second\n\nparagraph\n\n1. again\n\n- bullet");
    let document = part(&mut archive, "word/document.xml");
    let numbering = part(&mut archive, "word/numbering.xml");

    assert_eq!(document.matches("<w:numId w:val=").count(), 4);
    assert_eq!(numbering.matches("<w:abstractNum ").count(), 3);
    for id in 1..=3 {
        assert!(numbering.contains(&format!(
            "<w:num w:numId=\"{id}\"><w:abstractNumId w:val=\"{id}\"/></w:num>"
        )));
    }
    assert!(!numbering.contains("startOverride"));
}

#[test]
fn nested_items_map_to_three_levels_and_deeper_ones_stay_on_the_last() {
    let mut archive = package("- a\n  - b\n    - c\n      - d");
    let document = part(&mut archive, "word/document.xml");
    let numbering = part(&mut archive, "word/numbering.xml");

    for (level, count) in [(0, 1), (1, 1), (2, 2)] {
        assert_eq!(
            document
                .matches(&format!("<w:ilvl w:val=\"{level}\"/>"))
                .count(),
            count,
            "level {level}"
        );
    }
    assert_eq!(numbering.matches("<w:lvl ").count(), 3);
}

#[test]
fn tables_have_bold_header_and_equal_grid_columns() {
    let mut archive = package("| A | B |\n| --- | --- |\n| one | two |");
    let document = part(&mut archive, "word/document.xml");

    assert!(document.contains("<w:tblHeader/>") && document.matches("<w:gridCol").count() == 2);
    assert!(document.contains("<w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">A"));
}

#[test]
fn code_blocks_keep_leading_spaces_on_each_line() {
    let mut archive = package("```rust\n  first\n second\n```");
    let document = part(&mut archive, "word/document.xml");

    assert_eq!(document.matches("w:pStyle w:val=\"Code\"").count(), 2);
    assert!(
        document.contains("xml:space=\"preserve\">  first")
            && document.contains("xml:space=\"preserve\"> second")
    );
    assert!(!document.contains("rust"));
}

#[test]
fn unsafe_xml_text_is_escaped_and_controls_are_dropped() {
    let mut archive = package("& < > \"\u{1} text");
    let document = part(&mut archive, "word/document.xml");

    assert!(document.contains("&amp; &lt; &gt; &quot; text"));
    assert!(!document.contains('\u{1}'));
    assert!(xml_is_well_formed(&document));
}

#[test]
fn empty_documents_have_one_empty_paragraph() {
    for body in ["", "\n\n"] {
        let mut archive = package(body);
        let document = part(&mut archive, "word/document.xml");
        assert_eq!(document.matches("<w:p>").count(), 1);
    }
}

#[test]
fn core_properties_hold_the_escaped_title() {
    let bytes =
        export_text_body("A & B", TextFormat::Document, "body", ExportFormat::Docx).expect("docx");
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let core = part(&mut archive, "docProps/core.xml");

    assert!(core.contains("<dc:title>A &amp; B</dc:title>"));
}

#[test]
fn large_documents_export_quickly() {
    let text = "paragraph **bold**\n".repeat(55_000);
    let started = std::time::Instant::now();

    let bytes = export_text_body("Large", TextFormat::Document, &text, ExportFormat::Docx);

    assert!(bytes.is_ok());
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
}

#[test]
fn text_body_export_matches_stored_document_and_rejects_wrong_formats() {
    let text = "# Title\n\nbody";
    let artifact = store()
        .create_text(
            "Title",
            TextPayload {
                format: TextFormat::Document,
                language: None,
                text: text.into(),
            },
            None,
            None,
            "agent",
            None,
        )
        .expect("artifact");
    let stored = export(&artifact, ExportFormat::Docx).expect("stored");
    let shown =
        export_text_body("Title", TextFormat::Document, text, ExportFormat::Docx).expect("shown");

    assert_eq!(stored, shown);
    assert!(export_text_body("Deck", TextFormat::Slides, text, ExportFormat::Docx).is_err());
    assert!(
        export_text_body(
            "Deck",
            TextFormat::Slides,
            "---\n---",
            ExportFormat::Markdown
        )
        .is_err()
    );
}
