use std::io::Cursor;

use zip::{ZipWriter, write::SimpleFileOptions};

use crate::docx_body::render_body;
use crate::docx_parts::{
    app_properties, content_types, core_properties, document_relationships, numbering,
    root_relationships, styles,
};
use crate::error::ArtifactError;
use crate::ooxml::zip_file;

pub(crate) fn docx(title: &str, text: &str) -> Result<Vec<u8>, ArtifactError> {
    let body = render_body(text);
    let document = document_xml(&body.xml);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    zip_file(&mut zip, options, "[Content_Types].xml", &content_types())?;
    zip_file(&mut zip, options, "_rels/.rels", &root_relationships())?;
    zip_file(&mut zip, options, "word/document.xml", &document)?;
    zip_file(&mut zip, options, "word/styles.xml", &styles())?;
    zip_file(
        &mut zip,
        options,
        "word/numbering.xml",
        &numbering(&body.numbering),
    )?;
    zip_file(
        &mut zip,
        options,
        "word/_rels/document.xml.rels",
        &document_relationships(&body.links),
    )?;
    zip_file(
        &mut zip,
        options,
        "docProps/core.xml",
        &core_properties(title),
    )?;
    zip_file(&mut zip, options, "docProps/app.xml", &app_properties())?;
    Ok(zip
        .finish()
        .map_err(|error| ArtifactError::Invalid(error.to_string()))?
        .into_inner())
}

fn document_xml(body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    )
}
