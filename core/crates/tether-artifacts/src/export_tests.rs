use super::*;
use crate::export_csv_sheet;
use crate::model::ArtifactKind;
use crate::payload::{
    CellFormat, DesignElement, DesignPayload, DocBlock, DocPayload, Sheet, SheetsPayload, Slide,
    SlidesPayload,
};
use crate::test_support::{meta, store};

#[test]
fn png_uses_saved_design_elements() {
    use flate2::read::ZlibDecoder;
    use std::io::Read;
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
