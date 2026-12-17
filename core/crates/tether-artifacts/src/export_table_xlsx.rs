use std::io::Cursor;

use zip::{ZipWriter, write::SimpleFileOptions};

use crate::csv_read::read_csv;
use crate::error::ArtifactError;
use crate::export_sheet::{excel_column, excel_table_sheet_name};
use crate::ooxml::{xml_text, zip_file};

const MAX_COLUMNS: usize = 16_384;
const MAX_ROWS: usize = 1_048_576;
const MAX_CELL_CHARS: usize = 32_767;

pub(crate) fn xlsx_table(title: &str, text: &str) -> Result<Vec<u8>, ArtifactError> {
    let rows = read_csv(text);
    validate_rows(&rows)?;

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    write_package(&mut zip, options, title, &rows)?;
    Ok(zip
        .finish()
        .map_err(|error| ArtifactError::Invalid(error.to_string()))?
        .into_inner())
}

fn validate_rows(rows: &[Vec<String>]) -> Result<(), ArtifactError> {
    if rows.len() > MAX_ROWS {
        return Err(ArtifactError::Invalid(
            "The table has too many rows for Excel.".into(),
        ));
    }
    let column_count = rows.iter().map(Vec::len).max().unwrap_or(0);
    if column_count > MAX_COLUMNS {
        return Err(ArtifactError::Invalid(
            "The table has too many columns for Excel.".into(),
        ));
    }
    if rows
        .iter()
        .flatten()
        .any(|cell| cell.chars().count() > MAX_CELL_CHARS)
    {
        return Err(ArtifactError::Invalid(
            "The table has a cell that is too long for Excel.".into(),
        ));
    }
    Ok(())
}

fn write_package(
    zip: &mut ZipWriter<Cursor<Vec<u8>>>,
    options: SimpleFileOptions,
    title: &str,
    rows: &[Vec<String>],
) -> Result<(), ArtifactError> {
    zip_file(zip, options, "[Content_Types].xml", &content_types())?;
    zip_file(zip, options, "_rels/.rels", &root_relationships())?;
    zip_file(zip, options, "docProps/core.xml", &core_properties(title))?;
    zip_file(zip, options, "docProps/app.xml", &app_properties())?;
    zip_file(zip, options, "xl/workbook.xml", &workbook_xml(title))?;
    zip_file(
        zip,
        options,
        "xl/_rels/workbook.xml.rels",
        &workbook_relationships(),
    )?;
    zip_file(zip, options, "xl/worksheets/sheet1.xml", &sheet_xml(rows))?;
    zip_file(zip, options, "xl/styles.xml", &styles())
}

fn content_types() -> String {
    "<?xml version=\"1.0\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/><Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/></Types>".into()
}

fn root_relationships() -> String {
    "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/><Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties\" Target=\"docProps/app.xml\"/></Relationships>".into()
}

fn core_properties(title: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title></cp:coreProperties>",
        xml_text(title)
    )
}

fn app_properties() -> String {
    "<?xml version=\"1.0\"?><Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"><Application>Tether</Application></Properties>".into()
}

fn workbook_xml(title: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>",
        xml_text(&excel_table_sheet_name(title))
    )
}

fn workbook_relationships() -> String {
    "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>".into()
}

fn sheet_xml(rows: &[Vec<String>]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetPr/>",
    );
    xml.push_str(&dimension(rows));
    xml.push_str(&sheet_views(rows));
    xml.push_str("<sheetFormatPr defaultRowHeight=\"15\"/>");
    xml.push_str(&column_widths(rows));
    xml.push_str(&sheet_data(rows));
    xml.push_str("</worksheet>");
    xml
}

fn dimension(rows: &[Vec<String>]) -> String {
    if rows.is_empty() {
        return "<dimension ref=\"A1\"/>".into();
    }
    let row_count = rows.len().max(1);
    let column_count = rows.iter().map(Vec::len).max().unwrap_or(1);
    format!(
        "<dimension ref=\"A1:{}{}\"/>",
        excel_column(column_count - 1),
        row_count
    )
}

fn sheet_views(rows: &[Vec<String>]) -> String {
    if rows.is_empty() {
        "<sheetViews><sheetView workbookViewId=\"0\"/></sheetViews>".into()
    } else {
        "<sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" state=\"frozen\"/></sheetView></sheetViews>".into()
    }
}

#[expect(
    clippy::format_push_string,
    reason = "Column XML is assembled in column order for one bounded export."
)]
fn column_widths(rows: &[Vec<String>]) -> String {
    let Some(column_count) = rows.iter().map(Vec::len).max() else {
        return "<cols/>".into();
    };
    let mut xml = String::from("<cols>");
    for column in 0..column_count {
        let longest = rows
            .iter()
            .filter_map(|row| row.get(column))
            .map(|cell| cell.chars().count())
            .max()
            .unwrap_or(0);
        let width = (longest + 2).clamp(8, 60);
        let number = column + 1;
        xml.push_str(&format!(
            "<col min=\"{number}\" max=\"{number}\" width=\"{width}\" customWidth=\"1\"/>"
        ));
    }
    xml.push_str("</cols>");
    xml
}

#[expect(
    clippy::format_push_string,
    reason = "Worksheet XML is assembled in row order for one bounded export."
)]
fn sheet_data(rows: &[Vec<String>]) -> String {
    let mut xml = String::from("<sheetData>");
    for (row_index, row) in rows.iter().enumerate() {
        let row_number = row_index + 1;
        xml.push_str(&format!("<row r=\"{row_number}\">"));
        for (column_index, cell) in row.iter().enumerate() {
            xml.push_str(&cell_xml(row_number, column_index, cell, row_index == 0));
        }
        xml.push_str("</row>");
    }
    xml.push_str("</sheetData>");
    xml
}

fn cell_xml(row: usize, column: usize, value: &str, header: bool) -> String {
    let address = format!("{}{}", excel_column(column), row);
    let style = if header { " s=\"1\"" } else { "" };
    if is_decimal_number(value) {
        format!("<c r=\"{address}\"{style}><v>{}</v></c>", xml_text(value))
    } else {
        format!(
            "<c r=\"{address}\"{style} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
            xml_text(value)
        )
    }
}

fn is_decimal_number(value: &str) -> bool {
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    let Some((integer, fraction)) = split_decimal(unsigned) else {
        return false;
    };
    if integer.is_empty()
        || !integer.chars().all(|character| character.is_ascii_digit())
        || fraction.is_some_and(str::is_empty)
        || fraction.is_some_and(|part| !part.chars().all(|character| character.is_ascii_digit()))
    {
        return false;
    }
    if integer.len() > 1 && integer.starts_with('0') {
        return false;
    }
    significant_digits(integer, fraction) <= 15
}

fn split_decimal(value: &str) -> Option<(&str, Option<&str>)> {
    let mut parts = value.split('.');
    let integer = parts.next()?;
    let fraction = parts.next();
    if parts.next().is_some() {
        None
    } else {
        Some((integer, fraction))
    }
}

fn significant_digits(integer: &str, fraction: Option<&str>) -> usize {
    let digits = format!("{integer}{}", fraction.unwrap_or_default());
    match digits.find(|character: char| character != '0') {
        Some(first) => digits.len() - first,
        None => 1,
    }
}

fn styles() -> String {
    "<?xml version=\"1.0\"?><styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"2\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/></cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles><dxfs count=\"0\"/><tableStyles count=\"0\" defaultTableStyle=\"TableStyleMedium2\" defaultPivotStyle=\"PivotStyleMedium9\"/></styleSheet>".into()
}
