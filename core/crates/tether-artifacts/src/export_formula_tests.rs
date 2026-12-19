use super::*;

use crate::model::ArtifactKind;
use crate::payload::{ArtifactPayload, Formula, Sheet, SheetsPayload, TextFormat};
use crate::test_support::{meta, store};

#[test]
fn csv_cell_protects_formula_triggers_and_keeps_numbers() {
    let cases = [
        ("=SUM(A1)", "'=SUM(A1)"),
        ("+3.2", "+3.2"),
        ("-5", "-5"),
        ("@name", "'@name"),
        ("\ttext", "'\ttext"),
        ("\rtext", "'\rtext"),
        ("-1e3", "-1e3"),
        ("", ""),
        ("'already text", "'already text"),
        ("say \"hi\"", "say \"\"hi\"\""),
    ];

    for (input, expected) in cases {
        assert_eq!(
            crate::export_formula::csv_cell(input),
            format!("\"{expected}\"")
        );
    }
}

#[test]
fn csv_export_protects_every_cell_in_a_workbook_sheet() {
    let artifact = store()
        .create(
            ArtifactKind::Sheets,
            meta("CSV safety"),
            ArtifactPayload::Sheets(SheetsPayload {
                sheets: vec![Sheet {
                    name: "Sheet".into(),
                    rows: vec![vec![
                        "=SUM(A1)".into(),
                        "+3.2".into(),
                        "-5".into(),
                        "@name".into(),
                        "\ttext".into(),
                        "\rtext".into(),
                    ]],
                    formulas: vec![],
                    cell_formats: vec![],
                }],
            }),
        )
        .unwrap();

    assert_eq!(
        export(&artifact, ExportFormat::Csv).unwrap(),
        b"\"'=SUM(A1)\",\"+3.2\",\"-5\",\"'@name\",\"'\ttext\",\"'\rtext\""
    );
}

#[test]
fn text_table_csv_export_uses_the_same_cell_protection() {
    let bytes = export_text_body(
        "Table",
        TextFormat::Table,
        "=SUM(A1),+3.2,@name",
        ExportFormat::Csv,
    )
    .unwrap();

    assert_eq!(bytes, b"\"'=SUM(A1)\",\"+3.2\",\"'@name\"");
}

#[test]
fn xlsx_refuses_each_blocked_function() {
    let functions = [
        "WEBSERVICE",
        "HYPERLINK",
        "DDE",
        "CALL",
        "REGISTER",
        "REGISTER.ID",
        "EXEC",
        "RTD",
        "FILTERXML",
        "IMPORTDATA",
    ];

    for function in functions {
        let error = crate::export_formula::check_formula("B2", &format!("={function} (A1)"));
        assert!(
            matches!(error, Err(ArtifactError::Invalid(message)) if message == format!("formula in B2 uses {function}, which an export cannot include"))
        );
    }
}

#[test]
fn xlsx_formula_checks_allow_strings_identifiers_and_safe_formulas() {
    for expression in [
        "=\"WEBSERVICE(\"",
        "=\"WEBSERVICE(\"\"HYPERLINK(\"",
        "=MYHYPERLINKS(A1)",
        "=SUM(A1:A2)",
        "=IF(A1>0,A1,0)",
        "=VLOOKUP(A1,B:C,2,FALSE)",
        "=A1",
    ] {
        assert!(crate::export_formula::check_formula("B2", expression).is_ok());
    }
}

#[test]
fn xlsx_formula_checks_cover_case_and_xlfn_prefixes() {
    for expression in [
        "=webservice(A1)",
        "=_xlfn.HyPeRlInK (A1)",
        "=_XLFN.importdata(A1)",
    ] {
        assert!(crate::export_formula::check_formula("B2", expression).is_err());
    }
}

#[test]
fn xlsx_formula_checks_reject_external_references_outside_strings() {
    for expression in ["=A1|B1", "=[book.xlsx]Sheet1!A1"] {
        let error = crate::export_formula::check_formula("B2", expression);

        assert!(
            matches!(error, Err(ArtifactError::Invalid(message)) if message == "formula in B2 uses an external reference")
        );
    }
    assert!(crate::export_formula::check_formula("B2", "=\"A1|[book.xlsx]\"").is_ok());
}

#[test]
fn xlsx_export_reports_the_formula_cell() {
    let artifact = store()
        .create(
            ArtifactKind::Sheets,
            meta("Formula safety"),
            ArtifactPayload::Sheets(SheetsPayload {
                sheets: vec![Sheet {
                    name: "Sheet".into(),
                    rows: vec![vec!["0".into(), "0".into()], vec!["0".into(), "0".into()]],
                    formulas: vec![Formula {
                        cell: "B2".into(),
                        expression: "=WEBSERVICE(A1)".into(),
                    }],
                    cell_formats: vec![],
                }],
            }),
        )
        .unwrap();

    let error = export(&artifact, ExportFormat::Xlsx);

    assert!(
        matches!(error, Err(ArtifactError::Invalid(message)) if message == "formula in B2 uses WEBSERVICE, which an export cannot include")
    );
}

#[test]
fn check_formula_does_not_panic_on_multibyte_text() {
    for expression in ["=ééé", "=日本語()", "=\u{1F600}+DD", "=é+DD"] {
        assert!(crate::export_formula::check_formula("A1", expression).is_ok());
    }
    assert!(crate::export_formula::check_formula("A1", "=\u{1F600}+DDE(1)").is_err());
    assert!(crate::export_formula::check_formula("A1", "=é+DDE(1)").is_err());
}
