use std::collections::HashSet;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use super::*;
use crate::docx_tests::xml_is_well_formed;
use crate::test_support::store;
use zip::ZipArchive;

fn package(text: &str) -> ZipArchive<Cursor<Vec<u8>>> {
    let bytes =
        export_text_body("Title", TextFormat::Slides, text, ExportFormat::Pptx).expect("pptx");
    ZipArchive::new(Cursor::new(bytes)).expect("zip")
}

fn part(archive: &mut ZipArchive<Cursor<Vec<u8>>>, name: &str) -> String {
    let mut file = archive.by_name(name).expect("part");
    let mut text = String::new();
    file.read_to_string(&mut text).expect("xml");
    text
}

fn names(archive: &mut ZipArchive<Cursor<Vec<u8>>>) -> Vec<String> {
    (0..archive.len())
        .map(|index| {
            archive
                .by_index(index)
                .expect("entry")
                .name()
                .expect("name")
                .into_owned()
        })
        .collect()
}

#[test]
fn pptx_has_required_parts_well_formed_content_types_and_relationship_targets() {
    let mut archive = package("# First\n\n---\n\n# Second");
    let package_names = names(&mut archive);
    let expected = [
        "[Content_Types].xml",
        "_rels/.rels",
        "docProps/core.xml",
        "docProps/app.xml",
        "ppt/presentation.xml",
        "ppt/_rels/presentation.xml.rels",
        "ppt/presProps.xml",
        "ppt/viewProps.xml",
        "ppt/tableStyles.xml",
        "ppt/theme/theme1.xml",
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        "ppt/slideLayouts/slideLayout1.xml",
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
        "ppt/slideLayouts/slideLayout2.xml",
        "ppt/slideLayouts/_rels/slideLayout2.xml.rels",
        "ppt/slides/slide1.xml",
        "ppt/slides/_rels/slide1.xml.rels",
        "ppt/slides/slide2.xml",
        "ppt/slides/_rels/slide2.xml.rels",
    ];

    assert_eq!(
        package_names.first().map(String::as_str),
        Some("[Content_Types].xml")
    );
    assert_eq!(package_names, expected);
    assert_all_parts_well_formed(&mut archive, &package_names);
    assert_content_type_overrides_exist(&mut archive, &package_names);
    assert_relationship_graph(&mut archive, &package_names);
}

fn assert_all_parts_well_formed(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    package_names: &[String],
) {
    for name in package_names {
        assert!(xml_is_well_formed(&part(archive, name)), "{name}");
    }
}

fn assert_content_type_overrides_exist(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    package_names: &[String],
) {
    let content_types = part(archive, "[Content_Types].xml");
    for part_name in attribute_values(&content_types, "PartName") {
        assert!(
            package_names.contains(&part_name[1..].to_owned()),
            "{part_name}"
        );
    }
    for name in package_names
        .iter()
        .filter(|name| name.starts_with("ppt/slides/slide") && is_xml(name))
    {
        assert!(
            content_types.contains(&format!("PartName=\"/{name}\"")),
            "missing override for {name}"
        );
    }
}

#[expect(
    clippy::excessive_nesting,
    reason = "The test helper walks each relationship part and its targets."
)]
fn assert_relationship_graph(archive: &mut ZipArchive<Cursor<Vec<u8>>>, package_names: &[String]) {
    let mut targets = HashSet::new();
    for name in package_names.iter().filter(|name| is_rels(name)) {
        let relationships = part(archive, name);
        let owner = relationship_owner(name);
        for target in relationship_targets(&relationships) {
            if target.external {
                continue;
            }
            let resolved = resolve_target(owner.as_deref(), &target.value);
            assert!(package_names.contains(&resolved), "{name} -> {resolved}");
            targets.insert(resolved);
        }
    }
    for name in package_names {
        if name != "[Content_Types].xml" && !is_rels(name) {
            assert!(targets.contains(name), "unreachable part {name}");
        }
    }
}

struct RelationshipTarget {
    value: String,
    external: bool,
}

fn relationship_targets(xml: &str) -> Vec<RelationshipTarget> {
    xml.split("<Relationship ")
        .skip(1)
        .map(|entry| RelationshipTarget {
            value: attribute_value(entry, "Target").expect("target"),
            external: attribute_value(entry, "TargetMode").as_deref() == Some("External"),
        })
        .collect()
}

fn relationship_owner(name: &str) -> Option<String> {
    if name == "_rels/.rels" {
        return None;
    }
    let path = Path::new(name);
    let file = path.file_name()?.to_str()?.strip_suffix(".rels")?;
    let parent = path.parent()?.parent()?;
    Some(parent.join(file).to_string_lossy().into_owned())
}

fn resolve_target(owner: Option<&str>, target: &str) -> String {
    let base = owner
        .and_then(|path| Path::new(path).parent())
        .unwrap_or(Path::new(""));
    let mut path = PathBuf::from(base);
    path.push(target);
    let mut normalized = Vec::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            std::path::Component::Normal(value) => normalized.push(value.to_owned()),
            _ => {}
        }
    }
    normalized
        .iter()
        .collect::<PathBuf>()
        .to_string_lossy()
        .into_owned()
}

fn is_rels(name: &str) -> bool {
    name == "_rels/.rels"
        || Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("rels"))
}

fn is_xml(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("xml"))
}

fn attribute_values(xml: &str, name: &str) -> Vec<String> {
    xml.split("<Override ")
        .skip(1)
        .filter_map(|entry| attribute_value(entry, name))
        .collect()
}

fn attribute_value(xml: &str, name: &str) -> Option<String> {
    let marker = format!("{name}=\"");
    let start = xml.find(&marker)? + marker.len();
    let end = xml[start..].find('"')?;
    Some(xml[start..start + end].to_owned())
}

fn placeholder_boxes(xml: &str) -> Vec<(u64, u64)> {
    xml.split("<p:sp>")
        .skip(1)
        .filter(|shape| shape.contains("<p:ph "))
        .filter_map(|shape| {
            Some((
                tagged_attribute(shape, "a:off", "x")?,
                tagged_attribute(shape, "a:ext", "cx")?,
            ))
        })
        .collect()
}

fn tagged_attribute(xml: &str, tag: &str, name: &str) -> Option<u64> {
    let start = xml.find(&format!("<{tag}"))?;
    attribute_value(&xml[start..], name)?.parse().ok()
}

#[test]
fn three_slides_have_sequential_slide_parts_and_ids() {
    let mut archive = package("# One\n\n---\n\n# Two\n\n---\n\n# Three");
    let presentation = part(&mut archive, "ppt/presentation.xml");

    assert!(archive.by_name("ppt/slides/slide1.xml").is_ok());
    assert!(archive.by_name("ppt/slides/slide2.xml").is_ok());
    assert!(archive.by_name("ppt/slides/slide3.xml").is_ok());
    assert!(
        presentation.contains("id=\"256\"")
            && presentation.contains("id=\"257\"")
            && presentation.contains("id=\"258\"")
    );
}

#[test]
fn title_and_subtitle_use_title_layout_placeholders() {
    let mut archive = package("# Title\n\nSubtitle");
    let slide = part(&mut archive, "ppt/slides/slide1.xml");
    let relationships = part(&mut archive, "ppt/slides/_rels/slide1.xml.rels");

    assert!(relationships.contains("slideLayout1.xml"));
    assert!(slide.contains("<p:ph type=\"title\"") && slide.contains("<p:ph type=\"subTitle\""));
    assert!(slide.contains("<a:t>Title</a:t>") && slide.contains("<a:t>Subtitle</a:t>"));
    assert!(slide.contains("sz=\"4400\"") && !slide.contains("algn=\"ctr\""));
}

#[test]
fn master_has_a_white_background_before_its_shape_tree() {
    let mut archive = package("# Title");
    let master = part(&mut archive, "ppt/slideMasters/slideMaster1.xml");

    let background = master.find("<p:bg>").expect("background");
    let shape_tree = master.find("<p:spTree>").expect("shape tree");
    assert!(background < shape_tree);
    assert!(
        master.contains("<p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg>")
    );
}

#[test]
fn master_text_styles_define_body_indentation_and_runs() {
    let mut archive = package("# Title");
    let master = part(&mut archive, "ppt/slideMasters/slideMaster1.xml");

    assert!(master.contains("<p:bodyStyle><a:lvl1pPr marL=\"342900\" indent=\"-342900\""));
    assert!(!master.contains("<p:titleStyle/>") && !master.contains("<p:otherStyle/>"));
}

#[test]
fn master_and_layout_placeholders_are_centered_in_the_slide_width() {
    let mut archive = package("# Title");
    for name in [
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/slideLayouts/slideLayout1.xml",
        "ppt/slideLayouts/slideLayout2.xml",
    ] {
        let xml = part(&mut archive, name);
        for (x, width) in placeholder_boxes(&xml) {
            assert_eq!(x * 2 + width, 12_192_000, "{name}");
        }
    }
}

#[test]
fn subtitle_lives_on_the_title_layout_and_uses_the_same_slide_index() {
    let mut archive = package("# Title\n\nSubtitle");
    let master = part(&mut archive, "ppt/slideMasters/slideMaster1.xml");
    let layout = part(&mut archive, "ppt/slideLayouts/slideLayout1.xml");
    let slide = part(&mut archive, "ppt/slides/slide1.xml");

    assert!(!master.contains("type=\"subTitle\""));
    assert_eq!(layout.matches("type=\"subTitle\"").count(), 1);
    assert!(layout.contains("<p:ph type=\"subTitle\" idx=\"1\""));
    assert!(slide.contains("<p:ph type=\"subTitle\" idx=\"1\""));
}

#[test]
fn slide_paragraphs_have_no_alignment_and_title_layout_styles_are_centered() {
    let mut archive = package("# Title\n\nSubtitle\n---\n# Content\n\nBody");
    for name in ["ppt/slides/slide1.xml", "ppt/slides/slide2.xml"] {
        assert!(!part(&mut archive, name).contains("algn="));
    }
    let title_layout = part(&mut archive, "ppt/slideLayouts/slideLayout1.xml");
    let content_layout = part(&mut archive, "ppt/slideLayouts/slideLayout2.xml");
    assert_eq!(title_layout.matches("<a:lvl1pPr algn=\"ctr\">").count(), 2);
    assert!(!content_layout.contains("algn=\"ctr\""));
}

#[test]
fn bullets_use_content_layout_levels_and_autofit() {
    let mut archive = package("# Title\n\n- top\n  - nested");
    let slide = part(&mut archive, "ppt/slides/slide1.xml");
    let relationships = part(&mut archive, "ppt/slides/_rels/slide1.xml.rels");

    assert!(relationships.contains("slideLayout2.xml"));
    assert!(slide.contains("<a:normAutofit/>") && slide.contains("char=\"&#8226;\""));
    assert!(slide.contains("<a:pPr lvl=\"1\">") && slide.contains("<a:t>nested</a:t>"));
}

#[test]
fn numbered_items_keep_non_one_start_values() {
    let mut archive = package("1. one\n3. three");
    let slide = part(&mut archive, "ppt/slides/slide1.xml");

    assert!(slide.contains("buAutoNum type=\"arabicPeriod\""));
    assert!(slide.contains("startAt=\"3\""));
}

#[test]
fn inline_marks_and_links_write_run_properties_and_distinct_relationships() {
    let mut archive = package(
        "**bold** *italic* `code` [one](https://one.test) [again](https://one.test) [two](https://two.test)",
    );
    let slide = part(&mut archive, "ppt/slides/slide1.xml");
    let relationships = part(&mut archive, "ppt/slides/_rels/slide1.xml.rels");

    assert!(
        slide.contains("b=\"1\"")
            && slide.contains("i=\"1\"")
            && slide.contains("typeface=\"Consolas\"")
    );
    assert_eq!(relationships.matches("TargetMode=\"External\"").count(), 2);
    assert_eq!(slide.matches("<a:hlinkClick").count(), 3);
    assert!(slide.contains("<a:hlinkClick r:id=\"rId2\"/>"));
    assert!(!slide.contains("ppaction://"));
}

#[test]
fn pptx_allows_only_safe_external_link_schemes() {
    let mut archive = package(
        "[http](http://one.test) [https](HTTPS://two.test) [mail](mailto:one@test) [file](file:///etc/passwd) [script](javascript:alert(1)) [data](data:text/plain,x) [unc](\\\\server\\share) [relative](docs/readme) [empty]()",
    );
    let slide = part(&mut archive, "ppt/slides/slide1.xml");
    let relationships = part(&mut archive, "ppt/slides/_rels/slide1.xml.rels");

    assert_eq!(relationships.matches("TargetMode=\"External\"").count(), 3);
    assert_eq!(slide.matches("<a:hlinkClick").count(), 3);
    for label in ["file", "script", "data", "unc", "relative", "empty"] {
        assert!(slide.contains(label));
    }
}

#[test]
fn code_blocks_keep_one_monospace_paragraph_per_line_and_leading_spaces() {
    let mut archive = package("```rust\n  first\n second\n```");
    let slide = part(&mut archive, "ppt/slides/slide1.xml");

    assert_eq!(slide.matches("typeface=\"Consolas\"").count(), 2);
    assert!(slide.contains("<a:t>  first</a:t>") && slide.contains("<a:t> second</a:t>"));
}

#[test]
fn tables_are_plain_paragraphs_with_pipe_separators() {
    let mut archive = package("| A | B |\n| --- | --- |\n| one | two |");
    let slide = part(&mut archive, "ppt/slides/slide1.xml");

    assert!(
        slide.contains("<a:t>A</a:t>")
            && slide.contains("<a:t> | </a:t>")
            && slide.contains("<a:t>B</a:t>")
    );
    assert!(!slide.contains("<a:tbl"));
}

#[test]
fn unsafe_text_is_escaped_controls_are_dropped_and_xml_stays_well_formed() {
    let mut archive = package("# A & <\u{1}");
    let slide = part(&mut archive, "ppt/slides/slide1.xml");

    assert!(slide.contains("A &amp; &lt;") && !slide.contains('\u{1}'));
    assert!(xml_is_well_formed(&slide));
}

#[test]
fn slide_without_title_has_an_empty_title_placeholder() {
    let mut archive = package("A body without a heading");
    let slide = part(&mut archive, "ppt/slides/slide1.xml");

    assert!(
        slide.contains("<p:ph type=\"title\"")
            && slide.contains("<a:t>A body without a heading</a:t>")
    );
    assert!(!slide.contains("<a:t></a:t>"));
}

#[test]
fn one_hundred_slides_export_within_the_time_budget() {
    let text = (1..=100)
        .map(|number| format!("# Slide {number}"))
        .collect::<Vec<_>>()
        .join("\n---\n");
    let started = std::time::Instant::now();

    let bytes = export_text_body("Large", TextFormat::Slides, &text, ExportFormat::Pptx);

    assert!(bytes.is_ok());
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
}

#[test]
fn text_body_export_matches_stored_slides_and_rejects_document_pptx() {
    let text = "# Title\n\nbody";
    let artifact = store()
        .create_text(
            "Title",
            TextPayload {
                format: TextFormat::Slides,
                language: None,
                text: text.into(),
            },
            None,
            None,
            "agent",
            None,
        )
        .expect("artifact");
    let stored = export(&artifact, ExportFormat::Pptx).expect("stored");
    let shown =
        export_text_body("Title", TextFormat::Slides, text, ExportFormat::Pptx).expect("shown");

    assert_eq!(stored, shown);
    assert!(export_text_body("Document", TextFormat::Document, text, ExportFormat::Pptx).is_err());
}
