use std::collections::{HashMap, HashSet};

use zip::{ZipWriter, write::SimpleFileOptions};

use crate::csv_read::read_csv;
use crate::error::ArtifactError;
use crate::export_formula::{check_formula, csv_cell, needs_csv_prefix};
use crate::model::Artifact;
use crate::ooxml::{xml_text, zip_file};
use crate::payload::{ArtifactPayload, CellFormat, Formula, Sheet};

pub(crate) fn csv(a: &Artifact) -> Result<Vec<u8>, ArtifactError> {
    let rows: Vec<Vec<String>> = match &a.payload {
        ArtifactPayload::Sheets(_) => return export_csv_sheet(a, 0),
        ArtifactPayload::Data(p) => {
            let mut out = vec![p.columns.clone()];
            out.extend(p.rows.iter().map(|r| {
                r.iter()
                    .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                    .collect()
            }));
            out
        }
        _ => return Err(ArtifactError::Invalid("CSV requires sheets or data".into())),
    };
    Ok(csv_rows(rows))
}

/// Exports one named workbook sheet as CSV.
///
/// # Errors
/// Returns an error for a non-workbook artifact or missing sheet index.
pub fn export_csv_sheet(a: &Artifact, sheet_index: usize) -> Result<Vec<u8>, ArtifactError> {
    let ArtifactPayload::Sheets(workbook) = &a.payload else {
        return Err(ArtifactError::Invalid(
            "CSV sheet export requires a workbook".into(),
        ));
    };
    let sheet = workbook
        .sheets
        .get(sheet_index)
        .ok_or_else(|| ArtifactError::Invalid("sheet index is out of range".into()))?;
    Ok(csv_rows(sheet.rows.clone()))
}

pub(crate) fn csv_text(text: &str) -> Vec<u8> {
    let rows = read_csv(text);
    if rows.iter().flatten().any(|value| needs_csv_prefix(value)) {
        csv_rows(rows)
    } else {
        text.as_bytes().to_vec()
    }
}

fn csv_rows(rows: Vec<Vec<String>>) -> Vec<u8> {
    rows.into_iter()
        .map(|r| {
            r.into_iter()
                .map(|v| csv_cell(&v))
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join("\n")
        .into_bytes()
}

#[expect(
    clippy::too_many_lines,
    reason = "XLSX package parts are assembled together for consistency"
)]
#[expect(
    clippy::format_push_string,
    reason = "workbook XML is bounded by the artifact payload limit"
)]
pub(crate) fn xlsx(a: &Artifact) -> Result<Vec<u8>, ArtifactError> {
    let ArtifactPayload::Sheets(workbook) = &a.payload else {
        return Err(ArtifactError::Invalid("XLSX requires sheets".into()));
    };
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    let mut content_types = String::from(
        "<?xml version=\"1.0\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>",
    );
    for index in 1..=workbook.sheets.len() {
        content_types.push_str(&format!("<Override PartName=\"/xl/worksheets/sheet{index}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"));
    }
    content_types.push_str("</Types>");
    zip_file(&mut zip, options, "[Content_Types].xml", &content_types)?;
    zip_file(
        &mut zip,
        options,
        "_rels/.rels",
        "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>",
    )?;
    let mut workbook_xml = String::from(
        "<?xml version=\"1.0\"?><workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>",
    );
    let mut relationships = String::from(
        "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    let mut used_names = HashSet::new();
    for (index, sheet) in workbook.sheets.iter().enumerate() {
        let number = index + 1;
        let name = excel_sheet_name(&sheet.name, number, &mut used_names);
        workbook_xml.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{number}\" r:id=\"rId{number}\"/>",
            xml_text(&name)
        ));
        relationships.push_str(&format!("<Relationship Id=\"rId{number}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{number}.xml\"/>"));
        zip_file(
            &mut zip,
            options,
            &format!("xl/worksheets/sheet{number}.xml"),
            &worksheet_xml(sheet)?,
        )?;
    }
    workbook_xml.push_str("</sheets></workbook>");
    relationships.push_str("</Relationships>");
    zip_file(&mut zip, options, "xl/workbook.xml", &workbook_xml)?;
    zip_file(
        &mut zip,
        options,
        "xl/_rels/workbook.xml.rels",
        &relationships,
    )?;
    Ok(zip
        .finish()
        .map_err(|error| ArtifactError::Invalid(error.to_string()))?
        .into_inner())
}

#[expect(
    clippy::excessive_nesting,
    reason = "each worksheet cell is serialized in row order"
)]
#[expect(
    clippy::format_push_string,
    reason = "worksheet XML is bounded by the artifact payload limit"
)]
fn worksheet_xml(sheet: &Sheet) -> Result<String, ArtifactError> {
    let (formulas, formats) = worksheet_indexes(sheet);
    let mut xml = String::from(
        "<?xml version=\"1.0\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>",
    );
    for (row_index, row) in sheet.rows.iter().enumerate() {
        let row_number = row_index + 1;
        xml.push_str(&format!("<row r=\"{row_number}\">"));
        for (column_index, value) in row.iter().enumerate() {
            let address = format!("{}{}", excel_column(column_index), row_number);
            if let Some(formula) = formulas.get(&address.to_ascii_uppercase()) {
                check_formula(&address, &formula.expression)?;
                xml.push_str(&format!(
                    "<c r=\"{address}\"><f>{}</f></c>",
                    xml_text(formula.expression.trim_start_matches('='))
                ));
            } else {
                let kind = formats
                    .get(&address.to_ascii_uppercase())
                    .map(|format| format.kind.as_str());
                match kind {
                    Some("number") if value.parse::<f64>().is_ok_and(f64::is_finite) => {
                        xml.push_str(&format!(
                            "<c r=\"{address}\"><v>{}</v></c>",
                            xml_text(value)
                        ));
                    }
                    Some("boolean") => xml.push_str(&format!(
                        "<c r=\"{address}\" t=\"b\"><v>{}</v></c>",
                        u8::from(value.eq_ignore_ascii_case("true"))
                    )),
                    _ => xml.push_str(&format!(
                        "<c r=\"{address}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
                        xml_text(value)
                    )),
                }
            }
        }
        xml.push_str("</row>");
    }
    xml.push_str("</sheetData></worksheet>");
    Ok(xml)
}

fn worksheet_indexes(sheet: &Sheet) -> (HashMap<String, &Formula>, HashMap<String, &CellFormat>) {
    let formulas = sheet
        .formulas
        .iter()
        .map(|formula| (formula.cell.to_ascii_uppercase(), formula))
        .collect();
    let formats = sheet
        .cell_formats
        .iter()
        .map(|format| (format.cell.to_ascii_uppercase(), format))
        .collect();
    (formulas, formats)
}

pub(crate) fn excel_column(mut index: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, char::from(b'A' + u8::try_from(index % 26).unwrap_or(0)));
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name
}

fn excel_sheet_name(name: &str, number: usize, used_names: &mut HashSet<String>) -> String {
    let clean = clean_sheet_name(name).chars().take(31).collect::<String>();
    let base = if clean.trim().is_empty() {
        format!("Sheet {number}")
    } else {
        clean
    };
    for occurrence in 1.. {
        let suffix = if occurrence == 1 {
            String::new()
        } else {
            format!(" ({occurrence})")
        };
        let suffix_length = suffix.chars().count();
        let candidate = if suffix_length >= 31 {
            suffix.chars().take(31).collect()
        } else {
            format!(
                "{}{}",
                base.chars().take(31 - suffix_length).collect::<String>(),
                suffix
            )
        };
        if used_names.insert(candidate.to_ascii_lowercase()) {
            return candidate;
        }
    }
    base.chars().take(31).collect()
}

pub(crate) fn excel_table_sheet_name(name: &str) -> String {
    let clean = clean_sheet_name(name);
    let clean = clean
        .trim_matches('\'')
        .chars()
        .take(31)
        .collect::<String>();
    if clean.is_empty() {
        "Sheet1".into()
    } else {
        clean
    }
}

fn clean_sheet_name(name: &str) -> String {
    name.chars()
        .filter(|character| !matches!(character, '/' | '\\' | '?' | '*' | '[' | ']' | ':'))
        .collect()
}
