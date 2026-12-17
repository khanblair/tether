use crate::error::ArtifactError;
use crate::export_image::{png, svg};
use crate::export_pdf::pdf;
use crate::export_sheet::{csv, xlsx};
use crate::model::Artifact;
use crate::payload::{ArtifactPayload, DocBlock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// A portable output format supported by artifact export.
pub enum ExportFormat {
    /// Markdown text.
    Markdown,
    /// Document PDF.
    Pdf,
    /// Presentation PDF.
    PdfDeck,
    /// Comma-separated values.
    Csv,
    /// Excel workbook.
    Xlsx,
    /// Scalable vector image.
    Svg,
    /// Raster image.
    Png,
    /// JSON data.
    Json,
    /// Chart image.
    ChartImage,
    /// HTML page.
    Html,
    /// Plain text.
    Text,
}
/// Encodes an artifact in the requested portable format.
///
/// # Errors
/// Returns an error for invalid content or an incompatible format.
pub fn export(artifact: &Artifact, format: ExportFormat) -> Result<Vec<u8>, ArtifactError> {
    artifact.payload.validate()?;
    if let ArtifactPayload::Text(payload) = &artifact.payload {
        return export_text(payload, format);
    }
    match format {
        ExportFormat::Markdown => Ok(markdown(artifact).into_bytes()),
        ExportFormat::Json => Ok(serde_json::to_vec_pretty(artifact)?),
        ExportFormat::Csv => csv(artifact),
        ExportFormat::Xlsx => xlsx(artifact),
        ExportFormat::Svg => Ok(svg(artifact).into_bytes()),
        ExportFormat::Png | ExportFormat::ChartImage => Ok(png(artifact)),
        ExportFormat::Pdf | ExportFormat::PdfDeck => Ok(pdf(artifact).into_bytes()),
        ExportFormat::Html | ExportFormat::Text => Err(ArtifactError::Invalid(
            "export format does not match artifact kind".into(),
        )),
    }
}

fn export_text(
    payload: &crate::payload::TextPayload,
    format: ExportFormat,
) -> Result<Vec<u8>, ArtifactError> {
    let matches = matches!(
        (payload.format, format),
        (
            crate::payload::TextFormat::Document | crate::payload::TextFormat::Slides,
            ExportFormat::Markdown,
        ) | (crate::payload::TextFormat::WebPage, ExportFormat::Html)
            | (crate::payload::TextFormat::Image, ExportFormat::Svg)
            | (crate::payload::TextFormat::Code, ExportFormat::Text)
            | (crate::payload::TextFormat::Table, ExportFormat::Csv)
    );
    if matches {
        Ok(payload.text.as_bytes().to_vec())
    } else {
        Err(ArtifactError::Invalid(
            "export format does not match text artifact".into(),
        ))
    }
}
pub(crate) fn markdown(a: &Artifact) -> String {
    match &a.payload {
        ArtifactPayload::Docs(p) => p
            .blocks
            .iter()
            .map(|b| match b {
                DocBlock::Paragraph { text } => text.clone(),
                DocBlock::Heading { level, text } => {
                    format!("{} {}", "#".repeat(*level as usize), text)
                }
                DocBlock::Bullet { text } => format!("- {text}"),
                DocBlock::Code { language, code } => format!("```{language}\n{code}\n```"),
                DocBlock::Link { text, url } => format!("[{text}]({url})"),
                DocBlock::Image { alt, url } => format!("![{alt}]({url})"),
                DocBlock::Table { headers, rows } => format!(
                    "|{}|\n|{}|\n{}",
                    headers.join("|"),
                    headers.iter().map(|_| "---").collect::<Vec<_>>().join("|"),
                    rows.iter()
                        .map(|r| format!("|{}|", r.join("|")))
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
            })
            .collect::<Vec<_>>()
            .join("\n\n"),
        ArtifactPayload::Slides(p) => p
            .slides
            .iter()
            .enumerate()
            .map(|(i, s)| {
                format!(
                    "# {}\n\n{}\n\n{}\n\n<!-- slide {} -->",
                    s.title,
                    s.body.join("\n"),
                    s.elements
                        .iter()
                        .filter_map(|element| element.text.as_deref())
                        .collect::<Vec<_>>()
                        .join("\n"),
                    i + 1
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => format!(
            "# {}\n\n{}",
            a.metadata.title,
            serde_json::to_string_pretty(&a.payload).unwrap_or_default()
        ),
    }
}

pub(crate) fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
