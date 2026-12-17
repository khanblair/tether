use crate::deck::parse_deck;
use crate::error::ArtifactError;
use crate::payload::{ArtifactPayload, DesignElement};

pub(crate) const MAX_BYTES: usize = 5 * 1024 * 1024;
pub(crate) const MAX_TEXT_BYTES: usize = 5 * 1024 * 1024;

impl ArtifactPayload {
    #[expect(
        clippy::excessive_nesting,
        reason = "validation checks each typed payload locally"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "all payload bounds are checked in one validation entry point"
    )]
    pub(crate) fn validate(&self) -> Result<(), ArtifactError> {
        match self {
            Self::Docs(p) if p.blocks.is_empty() => {
                return Err(ArtifactError::Invalid(
                    "A document needs at least one block.".into(),
                ));
            }
            Self::Slides(p) if p.slides.is_empty() => {
                return Err(ArtifactError::Invalid(
                    "A presentation needs at least one slide.".into(),
                ));
            }
            Self::Sheets(p) if p.sheets.is_empty() => {
                return Err(ArtifactError::Invalid(
                    "A workbook needs at least one sheet.".into(),
                ));
            }
            Self::Design(p) if p.width == 0 || p.height == 0 => {
                return Err(ArtifactError::Invalid(
                    "Design width and height must be positive.".into(),
                ));
            }
            Self::Data(p) if p.columns.is_empty() => {
                return Err(ArtifactError::Invalid(
                    "A dataset needs at least one column.".into(),
                ));
            }
            Self::Text(p) => validate_text(p)?,
            _ => {}
        }
        if let Self::Data(p) = self {
            if !matches!(p.view.as_str(), "table" | "chart") {
                return Err(ArtifactError::Invalid(
                    "The data view is not supported.".into(),
                ));
            }
            if p.rows.iter().any(|r| r.len() != p.columns.len()) {
                return Err(ArtifactError::Invalid(
                    "Every data row needs the same number of columns.".into(),
                ));
            }
            if p.table
                .visible_columns
                .iter()
                .any(|column| !p.columns.contains(column))
                || p.table
                    .sort_column
                    .as_ref()
                    .is_some_and(|column| !p.columns.contains(column))
            {
                return Err(ArtifactError::Invalid(
                    "Table settings refer to an unknown column.".into(),
                ));
            }
        }
        match self {
            Self::Design(p) => validate_elements(&p.elements)?,
            Self::Slides(p) => {
                let mut ids = std::collections::HashSet::new();
                for slide in &p.slides {
                    if !slide.id.is_empty() && !ids.insert(slide.id.as_str()) {
                        return Err(ArtifactError::Invalid("Slide IDs must be unique.".into()));
                    }
                    validate_elements(&slide.elements)?;
                }
            }
            _ => {}
        }
        if !matches!(self, Self::Text(_)) {
            let size = serde_json::to_vec(self)?.len();
            if size > MAX_BYTES {
                return Err(ArtifactError::Oversize {
                    actual: size,
                    maximum: MAX_BYTES,
                });
            }
        }
        Ok(())
    }
}

fn validate_text(payload: &crate::payload::TextPayload) -> Result<(), ArtifactError> {
    let bytes = payload.text.len();
    if bytes > MAX_TEXT_BYTES {
        return Err(ArtifactError::Invalid(format!(
            "The body is too large: {bytes} bytes, the limit is {MAX_TEXT_BYTES}."
        )));
    }
    if payload.text.is_empty() {
        if matches!(payload.format, crate::payload::TextFormat::Slides) {
            parse_deck(&payload.text)?;
        }
        return Err(ArtifactError::Invalid("The body is empty.".into()));
    }
    if payload.language.as_ref().is_some_and(|language| {
        language.chars().count() > 32 || !matches!(payload.format, crate::payload::TextFormat::Code)
    }) {
        return Err(ArtifactError::Invalid(
            "A language is only for code and can have at most 32 characters.".into(),
        ));
    }
    match payload.format {
        crate::payload::TextFormat::Image => validate_svg(&payload.text),
        crate::payload::TextFormat::WebPage if !payload.text.contains('<') => {
            Err(ArtifactError::Invalid("A web page needs HTML tags.".into()))
        }
        crate::payload::TextFormat::WebPage if !payload.text.contains('>') => {
            Err(ArtifactError::Invalid("A web page needs HTML tags.".into()))
        }
        crate::payload::TextFormat::Table => validate_csv(&payload.text),
        crate::payload::TextFormat::Slides => parse_deck(&payload.text).map(|_| ()),
        crate::payload::TextFormat::Document
        | crate::payload::TextFormat::Code
        | crate::payload::TextFormat::WebPage => Ok(()),
    }
}

fn validate_svg(text: &str) -> Result<(), ArtifactError> {
    if text.to_ascii_lowercase().contains("<script") {
        return Err(ArtifactError::Invalid(
            "An SVG image must start with <svg and must not contain a script.".into(),
        ));
    }
    let mut body = text.trim_start();
    if body.starts_with("<?xml") {
        let Some(end) = body.find("?>") else {
            return Err(ArtifactError::Invalid(
                "An SVG image must start with <svg and must not contain a script.".into(),
            ));
        };
        body = body[end + 2..].trim_start();
    }
    if body.starts_with("<svg") {
        Ok(())
    } else {
        Err(ArtifactError::Invalid(
            "An SVG image must start with <svg and must not contain a script.".into(),
        ))
    }
}

fn validate_csv(text: &str) -> Result<(), ArtifactError> {
    let rows = parse_csv(text)
        .ok_or_else(|| ArtifactError::Invalid("The table is not valid CSV.".into()))?;
    let Some(header) = rows.first() else {
        return Err(ArtifactError::Invalid(
            "A table needs at least one row.".into(),
        ));
    };
    if rows.iter().any(|row| row.len() != header.len()) {
        return Err(ArtifactError::Invalid(
            "Every row of a table needs the same number of columns.".into(),
        ));
    }
    Ok(())
}

fn parse_csv(text: &str) -> Option<Vec<Vec<String>>> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut just_closed_quote = false;
    let mut at_field_start = true;
    let mut chars = normalized.chars().peekable();
    while let Some(character) = chars.next() {
        if !quoted && just_closed_quote && !matches!(character, ',' | '\n') {
            return None;
        }
        match (quoted, character) {
            (false, '"') if at_field_start => {
                quoted = true;
                just_closed_quote = false;
                at_field_start = false;
            }
            (true, '"') if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            (true, '"') => {
                quoted = false;
                just_closed_quote = true;
            }
            (false, ',') => {
                row.push(std::mem::take(&mut field));
                just_closed_quote = false;
                at_field_start = true;
            }
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                just_closed_quote = false;
                at_field_start = true;
            }
            (false, '"') => return None,
            (true, _) => field.push(character),
            (false, _) => {
                field.push(character);
                at_field_start = false;
            }
        }
    }
    if quoted {
        return None;
    }
    finish_csv_tail(field, &mut row, &mut rows, text.ends_with(','));
    (!rows.is_empty()).then_some(rows)
}

fn finish_csv_tail(
    field: String,
    row: &mut Vec<String>,
    rows: &mut Vec<Vec<String>>,
    trailing_comma: bool,
) {
    if !field.is_empty() || !row.is_empty() || trailing_comma {
        row.push(field);
    }
    if !row.is_empty() {
        rows.push(std::mem::take(row));
    }
}

fn validate_elements(elements: &[DesignElement]) -> Result<(), ArtifactError> {
    let mut ids = std::collections::HashSet::new();
    for element in elements {
        validate_element(element)?;
        if !element.id.is_empty() && !ids.insert(element.id.as_str()) {
            return Err(ArtifactError::Invalid("Element IDs must be unique.".into()));
        }
    }
    Ok(())
}

fn validate_element(element: &DesignElement) -> Result<(), ArtifactError> {
    if ![element.x, element.y, element.width, element.height]
        .into_iter()
        .all(f32::is_finite)
        || element.width < 0.0
        || element.height < 0.0
    {
        return Err(ArtifactError::Invalid(
            "The element geometry is invalid.".into(),
        ));
    }
    if !matches!(
        element.kind.as_str(),
        "rect" | "ellipse" | "path" | "text" | "image"
    ) {
        return Err(ArtifactError::Invalid(
            "The design element type is not supported.".into(),
        ));
    }
    if element.kind == "path" && element.path.as_deref().is_none_or(str::is_empty) {
        return Err(ArtifactError::Invalid(
            "A path element needs path data.".into(),
        ));
    }
    if let Some(source) = element.source.as_deref()
        && (!source.starts_with("data:image/png;base64,")
            && !source.starts_with("data:image/jpeg;base64,")
            && !source.starts_with("data:image/webp;base64,"))
    {
        return Err(ArtifactError::Invalid(
            "An image source must be an embedded image.".into(),
        ));
    }
    Ok(())
}
