use std::io::{Cursor, Read};

use super::*;
use crate::docx_tests::xml_is_well_formed;
use crate::model::ArtifactKind;
use crate::payload::{ArtifactPayload, TextFormat, TextPayload};
use crate::test_support::{meta, store};
use zip::ZipArchive;

fn package(title: &str, text: &str) -> ZipArchive<Cursor<Vec<u8>>> {
    let bytes =
        export_text_body(title, TextFormat::Table, text, ExportFormat::Xlsx).expect("xlsx export");
    ZipArchive::new(Cursor::new(bytes)).expect("zip package")
}

fn part(archive: &mut ZipArchive<Cursor<Vec<u8>>>, name: &str) -> String {
    let mut file = archive.by_name(name).expect("part");
    let mut text = String::new();
    file.read_to_string(&mut text).expect("xml text");
    text
}

#[test]
fn styles_have_no_empty_lists_that_the_schema_forbids() {
    // The schema wants at least one child in a `numFmts` list, so Excel may reject an empty one.
    let mut archive = package("Title", "Name\nTea");
    let styles = part(&mut archive, "xl/styles.xml");

    assert!(!styles.contains("<numFmts"));
    assert!(styles.contains("<cellXfs count=\"2\">"));
}

#[test]
fn xlsx_has_the_required_parts_in_order_and_valid_xml() {
    let mut archive = package("Title", "Name,Qty\nTea,12.5");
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
        "docProps/core.xml",
        "docProps/app.xml",
        "xl/workbook.xml",
        "xl/_rels/workbook.xml.rels",
        "xl/worksheets/sheet1.xml",
        "xl/styles.xml",
    ];

    assert_eq!(names, expected);

    for name in expected {
        assert!(xml_is_well_formed(&part(&mut archive, name)), "{name}");
    }
}

#[test]
fn xlsx_relationships_reach_every_internal_part() {
    let mut archive = package("Title", "Name,Qty\nTea,12.5");
    let parts = (0..archive.len())
        .map(|index| {
            archive
                .by_index(index)
                .expect("entry")
                .name()
                .expect("name")
                .into_owned()
        })
        .collect::<Vec<_>>();
    let relationships = parts
        .iter()
        .filter(|name| is_relationship_part(name))
        .map(|name| (name.clone(), part(&mut archive, name)))
        .collect::<Vec<_>>();
    let mut targets = Vec::new();

    for (relationship_part, xml) in relationships {
        for target in relationship_targets(&xml) {
            let resolved = resolve_target(&relationship_part, &target);
            assert!(
                parts.contains(&resolved),
                "{relationship_part} -> {resolved}"
            );
            targets.push(resolved);
        }
    }

    for name in parts {
        if name != "[Content_Types].xml" && !is_relationship_part(&name) {
            assert!(targets.contains(&name), "{name} has no relationship");
        }
    }
}

#[test]
fn xlsx_bolds_and_freezes_the_header_and_stores_decimal_numbers() {
    let mut archive = package("Title", "Name,Qty\nTea,12.5\nCoffee,007\n");
    let sheet = part(&mut archive, "xl/worksheets/sheet1.xml");
    let styles = part(&mut archive, "xl/styles.xml");

    assert!(sheet.contains("<c r=\"A1\" s=\"1\""));
    assert!(styles.contains("<fonts count=\"2\">") && styles.contains("<b/>"));
    assert!(sheet.contains("<c r=\"B2\"><v>12.5</v></c>"));
    assert!(sheet.contains("<c r=\"B3\" t=\"inlineStr\">") && sheet.contains(">007</t>"));
    assert!(sheet.contains("<pane ySplit=\"1\" topLeftCell=\"A2\" state=\"frozen\"/>"));
}

#[test]
fn xlsx_keeps_non_decimal_cells_as_text() {
    let text = "formula,plus,negative,exp,comma,number,zero,decimal,id\n=SUM(A1:A2),+5,-3,1e5,\"1,000\",-3,0,0.5,1234567890123456";
    let mut archive = package("Title", text);
    let sheet = part(&mut archive, "xl/worksheets/sheet1.xml");

    assert!(sheet.contains("<c r=\"A2\" t=\"inlineStr\">") && sheet.contains(">=SUM(A1:A2)</t>"));
    assert!(sheet.contains("<c r=\"B2\" t=\"inlineStr\">") && sheet.contains(">+5</t>"));
    assert!(sheet.contains("<c r=\"C2\"><v>-3</v></c>"));
    assert!(sheet.contains("<c r=\"D2\" t=\"inlineStr\">") && sheet.contains(">1e5</t>"));
    assert!(sheet.contains("<c r=\"E2\" t=\"inlineStr\">") && sheet.contains(">1,000</t>"));
    assert!(sheet.contains("<c r=\"F2\"><v>-3</v></c>"));
    assert!(
        sheet.contains("<c r=\"G2\"><v>0</v></c>") && sheet.contains("<c r=\"H2\"><v>0.5</v></c>")
    );
    assert!(
        sheet.contains("<c r=\"I2\" t=\"inlineStr\">") && sheet.contains(">1234567890123456</t>")
    );
    assert!(!sheet.contains("<f>"));
}

#[test]
fn xlsx_keeps_formula_like_table_cells_as_text() {
    let mut archive = package("Title", "value\n=WEBSERVICE(A1)|[book.xlsx]");
    let sheet = part(&mut archive, "xl/worksheets/sheet1.xml");

    assert!(
        sheet.contains("<c r=\"A2\" t=\"inlineStr\">")
            && sheet.contains(">=WEBSERVICE(A1)|[book.xlsx]</t>")
    );
    assert!(!sheet.contains("<f>"));
}

#[test]
fn xlsx_sanitizes_and_limits_the_sheet_name() {
    let title = "'abcdefghijklmnopqrstuvwxyz123456789[]:*?/\\'";
    let mut archive = package(title, "a");
    let workbook = part(&mut archive, "xl/workbook.xml");

    assert!(workbook.contains("name=\"abcdefghijklmnopqrstuvwxyz12345\""));
}

#[test]
fn xlsx_uses_sheet1_for_an_empty_cleaned_name() {
    let mut archive = package("'[]:*?/\\'", "a");
    let workbook = part(&mut archive, "xl/workbook.xml");

    assert!(workbook.contains("name=\"Sheet1\""));
}

#[test]
fn xlsx_uses_character_counts_for_bounded_column_widths() {
    let text = format!("a,b,c\n{}, {},x", "é".repeat(10), "a".repeat(100));
    let mut archive = package("Title", &text);
    let sheet = part(&mut archive, "xl/worksheets/sheet1.xml");

    assert!(sheet.contains("<col min=\"1\" max=\"1\" width=\"12\" customWidth=\"1\"/>"));
    assert!(sheet.contains("<col min=\"2\" max=\"2\" width=\"60\" customWidth=\"1\"/>"));
    assert!(sheet.contains("<col min=\"3\" max=\"3\" width=\"8\" customWidth=\"1\"/>"));
}

#[test]
fn xlsx_escapes_text_and_drops_xml_controls() {
    let text = "one,two,three,four\nA&B,<tag>,\"quote\"\"here\",bad\u{1}";
    let mut archive = package("Title", text);
    let sheet = part(&mut archive, "xl/worksheets/sheet1.xml");

    assert!(sheet.contains("A&amp;B") && sheet.contains("&lt;tag&gt;"));
    assert!(sheet.contains("quote&quot;here") && !sheet.contains('\u{1}'));
    assert!(xml_is_well_formed(&sheet));
}

#[test]
fn xlsx_rejects_too_many_rows() {
    let text = format!("header\n{}", "row\n".repeat(1_048_576));
    let error = export_text_body("Title", TextFormat::Table, &text, ExportFormat::Xlsx);

    assert!(
        matches!(error, Err(ArtifactError::Invalid(message)) if message == "The table has too many rows for Excel.")
    );
}

#[test]
fn xlsx_rejects_a_cell_over_the_excel_character_limit() {
    let text = format!("header\n{}", "a".repeat(32_768));
    let error = export_text_body("Title", TextFormat::Table, &text, ExportFormat::Xlsx);

    assert!(
        matches!(error, Err(ArtifactError::Invalid(message)) if message == "The table has a cell that is too long for Excel.")
    );
}

#[test]
fn xlsx_rejects_too_many_columns() {
    let text = vec![""; 16_385].join(",");
    let error = export_text_body("Title", TextFormat::Table, &text, ExportFormat::Xlsx);

    assert!(
        matches!(error, Err(ArtifactError::Invalid(message)) if message == "The table has too many columns for Excel.")
    );
}

#[test]
fn xlsx_exports_twenty_thousand_rows_quickly() {
    let row = (0..10)
        .map(|index| index.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let text = format!("{row}\n{}", format!("{row}\n").repeat(20_000));
    let started = std::time::Instant::now();

    let result = export_text_body("Large", TextFormat::Table, &text, ExportFormat::Xlsx);

    assert!(result.is_ok());
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
}

#[test]
fn xlsx_exports_an_empty_csv_as_an_empty_sheet() {
    let mut archive = package("Empty", "");
    let sheet = part(&mut archive, "xl/worksheets/sheet1.xml");

    assert!(sheet.contains("<dimension ref=\"A1\"/>") && sheet.contains("<sheetData></sheetData>"));
}

#[test]
fn xlsx_text_body_matches_a_stored_table_and_rejects_documents() {
    let text = "Name,Qty\nTea,12.5";
    let artifact = store()
        .create(
            ArtifactKind::Text,
            meta("Title"),
            ArtifactPayload::Text(TextPayload {
                format: TextFormat::Table,
                language: None,
                text: text.into(),
            }),
        )
        .expect("table artifact");
    let stored = export(&artifact, ExportFormat::Xlsx).expect("stored xlsx");
    let shown =
        export_text_body("Title", TextFormat::Table, text, ExportFormat::Xlsx).expect("shown xlsx");

    assert_eq!(stored, shown);
    assert!(export_text_body("Title", TextFormat::Document, text, ExportFormat::Xlsx).is_err());
}

fn relationship_targets(xml: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("Target=\"") {
        let value = &rest[start + 8..];
        let Some(end) = value.find('"') else {
            break;
        };
        targets.push(value[..end].to_owned());
        rest = &value[end + 1..];
    }
    targets
}

fn resolve_target(relationship_part: &str, target: &str) -> String {
    if relationship_part == "_rels/.rels" {
        return target.to_owned();
    }
    let source = relationship_part
        .strip_suffix(".rels")
        .expect("relationship suffix")
        .replace("/_rels/", "/");
    let base = source.rsplit_once('/').map_or("", |(parent, _)| parent);
    format!("{base}/{target}")
}

fn is_relationship_part(name: &str) -> bool {
    name == "_rels/.rels"
        || std::path::Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("rels"))
}
