use super::*;
use std::io::Read;

use crate::export_csv_sheet;
use crate::model::ArtifactKind;
use crate::payload::{
    CellFormat, DesignElement, DesignPayload, DocBlock, DocPayload, Formula, Sheet, SheetsPayload,
    Slide, SlidesPayload,
};
use crate::test_support::{meta, store};

#[test]
fn png_uses_saved_design_elements() {
    use flate2::read::ZlibDecoder;
    let artifact = store()
        .create(
            ArtifactKind::Design,
            meta("Red square"),
            ArtifactPayload::Design(DesignPayload {
                width: 4,
                height: 4,
                elements: vec![DesignElement {
                    id: "red-square".into(),
                    kind: "rect".into(),
                    x: 0.0,
                    y: 0.0,
                    width: 2.0,
                    height: 2.0,
                    text: None,
                    fill: Some("#ff0000".into()),
                    path: None,
                    source: None,
                }],
            }),
        )
        .unwrap();
    let image = export(&artifact, ExportFormat::Png).unwrap();
    let mut offset = 8;
    let mut pixels = Vec::new();
    while offset + 12 <= image.len() {
        let length = u32::from_be_bytes(image[offset..offset + 4].try_into().unwrap()) as usize;
        let kind = &image[offset + 4..offset + 8];
        if kind == b"IDAT" {
            ZlibDecoder::new(&image[offset + 8..offset + 8 + length])
                .read_to_end(&mut pixels)
                .unwrap();
            break;
        }
        offset += length + 12;
    }
    assert_eq!(&pixels[1..5], &[255, 0, 0, 255]);
    assert_eq!(
        &pixels[(4 * 4 + 1) * 3 + 1 + 3 * 4..(4 * 4 + 1) * 3 + 1 + 4 * 4],
        &[255, 255, 255, 255]
    );
}

#[test]
fn pdf_deck_draws_saved_slide_shapes() {
    let artifact = store()
        .create(
            ArtifactKind::Slides,
            meta("Deck"),
            ArtifactPayload::Slides(SlidesPayload {
                slides: vec![Slide {
                    id: "slide-1".into(),
                    title: "Title".into(),
                    body: vec!["Body".into()],
                    notes: String::new(),
                    elements: vec![DesignElement {
                        id: "red-shape".into(),
                        kind: "rect".into(),
                        x: 40.0,
                        y: 50.0,
                        width: 100.0,
                        height: 70.0,
                        text: None,
                        fill: Some("#ff0000".into()),
                        path: None,
                        source: None,
                    }],
                }],
            }),
        )
        .unwrap();
    let pdf = String::from_utf8(export(&artifact, ExportFormat::PdfDeck).unwrap()).unwrap();
    assert!(pdf.contains("/MediaBox [0 0 1280 720]"));
    assert!(pdf.contains("40 600 100 70 re f"));
}

#[test]
fn invalid_png_and_pdf_colors_fall_back_without_panicking() {
    let png_artifact = store()
        .create(
            ArtifactKind::Design,
            meta("Color"),
            ArtifactPayload::Design(DesignPayload {
                width: 2,
                height: 2,
                elements: vec![rect_with_fill("#1é123")],
            }),
        )
        .unwrap();
    let fallback_png = store()
        .create(
            ArtifactKind::Design,
            meta("Color"),
            ArtifactPayload::Design(DesignPayload {
                width: 2,
                height: 2,
                elements: vec![rect_with_fill("#12")],
            }),
        )
        .unwrap();

    let png = export(&png_artifact, ExportFormat::Png).unwrap();
    let fallback = export(&fallback_png, ExportFormat::Png).unwrap();
    assert_eq!(png, fallback);

    let invalid_pdf = slide_with_fill("#1é123");
    let fallback_pdf = slide_with_fill("#12");
    let invalid = export(&invalid_pdf, ExportFormat::PdfDeck).unwrap();
    let fallback = export(&fallback_pdf, ExportFormat::PdfDeck).unwrap();
    assert_eq!(invalid, fallback);
}

#[test]
fn valid_png_color_is_exported() {
    let artifact = store()
        .create(
            ArtifactKind::Design,
            meta("Color"),
            ArtifactPayload::Design(DesignPayload {
                width: 1,
                height: 1,
                elements: vec![rect_with_fill("#1a2b3c")],
            }),
        )
        .unwrap();

    let image = export(&artifact, ExportFormat::Png).unwrap();
    let fallback = store()
        .create(
            ArtifactKind::Design,
            meta("Color"),
            ArtifactPayload::Design(DesignPayload {
                width: 1,
                height: 1,
                elements: vec![rect_with_fill("#12")],
            }),
        )
        .unwrap();

    assert_ne!(image, export(&fallback, ExportFormat::Png).unwrap());
}

#[test]
fn non_finite_number_cells_are_written_as_text() {
    let artifact = store()
        .create(
            ArtifactKind::Sheets,
            meta("Numbers"),
            ArtifactPayload::Sheets(SheetsPayload {
                sheets: vec![Sheet {
                    name: "Numbers".into(),
                    rows: vec![vec!["NaN".into()]],
                    formulas: vec![],
                    cell_formats: vec![CellFormat {
                        cell: "A1".into(),
                        kind: "number".into(),
                        format: None,
                    }],
                }],
            }),
        )
        .unwrap();
    let bytes = export(&artifact, ExportFormat::Xlsx).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();

    assert!(sheet.contains("<c r=\"A1\" t=\"inlineStr\">") && sheet.contains(">NaN</t>"));
    assert!(!sheet.contains("<v>NaN</v>"));
}

fn rect_with_fill(fill: &str) -> DesignElement {
    DesignElement {
        id: String::new(),
        kind: "rect".into(),
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
        text: None,
        fill: Some(fill.into()),
        path: None,
        source: None,
    }
}

fn slide_with_fill(fill: &str) -> Artifact {
    store()
        .create(
            ArtifactKind::Slides,
            meta("Color"),
            ArtifactPayload::Slides(SlidesPayload {
                slides: vec![Slide {
                    id: "slide".into(),
                    title: "Title".into(),
                    body: vec![],
                    notes: String::new(),
                    elements: vec![rect_with_fill(fill)],
                }],
            }),
        )
        .unwrap()
}

#[test]
fn xlsx_normalizes_duplicate_sheet_names_with_unique_suffixes() {
    let artifact = store()
        .create(
            ArtifactKind::Sheets,
            meta("Book"),
            ArtifactPayload::Sheets(SheetsPayload {
                sheets: vec![
                    Sheet {
                        name: "A/B".into(),
                        rows: vec![vec!["one".into()]],
                        formulas: vec![],
                        cell_formats: vec![],
                    },
                    Sheet {
                        name: "AB".into(),
                        rows: vec![vec!["two".into()]],
                        formulas: vec![],
                        cell_formats: vec![],
                    },
                ],
            }),
        )
        .unwrap();
    let bytes = export(&artifact, ExportFormat::Xlsx).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut workbook = String::new();
    archive
        .by_name("xl/workbook.xml")
        .unwrap()
        .read_to_string(&mut workbook)
        .unwrap();

    assert!(workbook.contains("name=\"AB\"") && workbook.contains("name=\"AB (2)\""));
}

#[test]
fn png_rejects_a_payload_over_the_element_cap() {
    let element = rect_with_fill("#1a2b3c");
    let artifact = Artifact {
        id: crate::ArtifactId::new(),
        kind: ArtifactKind::Design,
        metadata: meta("Too many"),
        payload: ArtifactPayload::Design(DesignPayload {
            width: 1,
            height: 1,
            elements: vec![element; 2_001],
        }),
        revision: 0,
        created_at: 0,
        updated_at: 0,
        history: vec![],
    };

    assert!(matches!(
        export(&artifact, ExportFormat::Png),
        Err(ArtifactError::Invalid(message)) if message == "A design can have at most 2000 elements."
    ));
}

#[test]
fn xlsx_lookup_maps_handle_many_formulas_quickly() {
    let row_count = 10_000;
    let rows = (0..row_count)
        .map(|_| vec!["1".into(), "2".into()])
        .collect();
    let formulas = (1..=row_count)
        .flat_map(|row| {
            [
                Formula {
                    cell: format!("A{row}"),
                    expression: format!("=B{row}"),
                },
                Formula {
                    cell: format!("B{row}"),
                    expression: format!("=A{row}"),
                },
            ]
        })
        .collect();
    let artifact = store()
        .create(
            ArtifactKind::Sheets,
            meta("Many formulas"),
            ArtifactPayload::Sheets(SheetsPayload {
                sheets: vec![Sheet {
                    name: "Sheet".into(),
                    rows,
                    formulas,
                    cell_formats: vec![],
                }],
            }),
        )
        .unwrap();
    let started = std::time::Instant::now();

    let bytes = export(&artifact, ExportFormat::Xlsx);

    assert!(bytes.is_ok());
    // A loose bound: it guards against a blowup, and a loaded machine must not fail it.
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

#[test]
fn pdf_doc_contains_table_rows() {
    let artifact = store()
        .create(
            ArtifactKind::Docs,
            meta("Table"),
            ArtifactPayload::Docs(DocPayload {
                blocks: vec![DocBlock::Table {
                    headers: vec!["Name".into()],
                    rows: vec![vec!["OnlyRow".into()]],
                }],
            }),
        )
        .unwrap();
    let pdf = String::from_utf8(export(&artifact, ExportFormat::Pdf).unwrap()).unwrap();
    assert!(pdf.contains("OnlyRow"));
}

#[test]
fn each_workbook_sheet_has_its_own_csv_export() {
    let artifact = store()
        .create(
            ArtifactKind::Sheets,
            meta("Book"),
            ArtifactPayload::Sheets(SheetsPayload {
                sheets: vec![
                    Sheet {
                        name: "One".into(),
                        rows: vec![vec!["first".into()]],
                        formulas: vec![],
                        cell_formats: vec![],
                    },
                    Sheet {
                        name: "Two".into(),
                        rows: vec![vec!["second".into()]],
                        formulas: vec![],
                        cell_formats: vec![],
                    },
                ],
            }),
        )
        .unwrap();
    assert_eq!(export_csv_sheet(&artifact, 0).unwrap(), b"\"first\"");
    assert_eq!(export_csv_sheet(&artifact, 1).unwrap(), b"\"second\"");
    assert!(export_csv_sheet(&artifact, 2).is_err());
}

#[test]
fn xlsx_has_workbook_relationships_and_escaped_cells() {
    use std::io::Read;

    let store = store();
    let artifact = store
        .create(
            ArtifactKind::Sheets,
            meta("Costs"),
            ArtifactPayload::Sheets(SheetsPayload {
                sheets: vec![Sheet {
                    name: "Budget".into(),
                    rows: vec![
                        vec!["Item".into(), "Amount".into()],
                        vec!["R&D".into(), "3".into()],
                    ],
                    formulas: vec![],
                    cell_formats: vec![CellFormat {
                        cell: "B2".into(),
                        kind: "number".into(),
                        format: None,
                    }],
                }],
            }),
        )
        .unwrap();
    let bytes = export(&artifact, ExportFormat::Xlsx).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    assert!(archive.by_name("_rels/.rels").is_ok());
    assert!(archive.by_name("xl/_rels/workbook.xml.rels").is_ok());
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("R&amp;D"));
    assert!(sheet.contains("<c r=\"B2\"><v>3</v></c>"));
}
