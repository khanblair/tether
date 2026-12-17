use serde::{Deserialize, Serialize};

use crate::error::ArtifactError;
use crate::formula;
use crate::model::ArtifactKind;

/// Tagged, typed editor content.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "content", rename_all = "lowercase")]
pub enum ArtifactPayload {
    /// Document blocks.
    Docs(DocPayload),
    /// Presentation slides.
    Slides(SlidesPayload),
    /// Workbook sheets.
    Sheets(SheetsPayload),
    /// Ordered visual elements.
    Design(DesignPayload),
    /// Dataset and view settings.
    Data(DataPayload),
    /// Agent-created text content.
    Text(TextPayload),
}

/// The format of an agent-created text artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextFormat {
    /// Markdown document.
    Document,
    /// Markdown slide deck.
    Slides,
    /// One HTML page.
    WebPage,
    /// One SVG image.
    Image,
    /// One source code file.
    Code,
    /// Comma-separated values.
    Table,
}

/// A single text body and its format metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextPayload {
    /// Body format.
    pub format: TextFormat,
    /// Optional source language for code.
    #[serde(default)]
    pub language: Option<String>,
    /// Text body.
    pub text: String,
}

/// Ordered document blocks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DocPayload {
    /// Blocks in reading order.
    pub blocks: Vec<DocBlock>,
}
/// A supported rich text block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum DocBlock {
    /// Plain paragraph.
    Paragraph {
        /// Paragraph text.
        text: String,
    },
    /// Heading with a level and text.
    Heading {
        /// Heading depth.
        level: u8,
        /// Heading text.
        text: String,
    },
    /// Bulleted item.
    Bullet {
        /// Item text.
        text: String,
    },
    /// Fenced code block.
    Code {
        /// Language hint.
        language: String,
        /// Code text.
        code: String,
    },
    /// Link with display text.
    Link {
        /// Display text.
        text: String,
        /// Destination URL.
        url: String,
    },
    /// Image reference.
    Image {
        /// Alternative text.
        alt: String,
        /// Image URL.
        url: String,
    },
    /// Table with headers and rows.
    Table {
        /// Header cells.
        headers: Vec<String>,
        /// Body rows.
        rows: Vec<Vec<String>>,
    },
}
/// Ordered presentation deck.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlidesPayload {
    /// Slides in display order.
    pub slides: Vec<Slide>,
}
/// One presentation slide.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    /// Stable slide ID.
    #[serde(default)]
    pub id: String,
    /// Slide title.
    pub title: String,
    /// Body lines.
    #[serde(default)]
    pub body: Vec<String>,
    /// Presenter notes.
    #[serde(default)]
    pub notes: String,
    /// Ordered visual elements.
    #[serde(default)]
    pub elements: Vec<DesignElement>,
}
/// Ordered workbook sheets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetsPayload {
    /// Sheets in tab order.
    pub sheets: Vec<Sheet>,
}
/// One editable grid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    /// Sheet tab name.
    pub name: String,
    /// Raw cell values by row and column.
    pub rows: Vec<Vec<String>>,
    /// Formula definitions keyed by cell address.
    #[serde(default)]
    pub formulas: Vec<Formula>,
    /// Typed cell formats keyed by address.
    #[serde(default)]
    pub cell_formats: Vec<CellFormat>,
}
/// A cell's exported value type and optional format hint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellFormat {
    /// A1-style cell address.
    pub cell: String,
    /// Text, number, or boolean.
    pub kind: String,
    /// Optional display format.
    #[serde(default)]
    pub format: Option<String>,
}
/// A formula attached to a cell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Formula {
    /// A1-style cell address.
    pub cell: String,
    /// Bounded arithmetic expression.
    pub expression: String,
}
/// Evaluates bounded arithmetic formulas and detects cycles.
///
/// # Errors
/// Returns an error for an invalid reference, expression, or cycle.
pub fn evaluate_sheet(sheet: &Sheet) -> Result<Vec<Vec<String>>, ArtifactError> {
    formula::evaluate_sheet(sheet)
}
/// Design canvas dimensions and ordered elements.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DesignPayload {
    /// Canvas width in pixels.
    pub width: u32,
    /// Canvas height in pixels.
    pub height: u32,
    /// Elements in paint order.
    pub elements: Vec<DesignElement>,
}
/// One shape, path, text item, or embedded image.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DesignElement {
    /// Stable element ID.
    #[serde(default)]
    pub id: String,
    /// Element variant name.
    pub kind: String,
    /// Left coordinate.
    pub x: f32,
    /// Top coordinate.
    pub y: f32,
    /// Width in canvas units.
    pub width: f32,
    /// Height in canvas units.
    pub height: f32,
    /// Text content when this is a text item.
    #[serde(default)]
    pub text: Option<String>,
    /// Fill or stroke color.
    #[serde(default)]
    pub fill: Option<String>,
    /// SVG path data when this is a path.
    #[serde(default)]
    pub path: Option<String>,
    /// Embedded data URL when this is an image.
    #[serde(default)]
    pub source: Option<String>,
}
/// Typed local dataset and saved view settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataPayload {
    /// Column names in storage order.
    pub columns: Vec<String>,
    /// Typed JSON values by row and column.
    pub rows: Vec<Vec<serde_json::Value>>,
    /// Optional chart configuration.
    #[serde(default)]
    pub chart: Option<ChartSpec>,
    /// Saved read-only filter expression.
    #[serde(default)]
    pub query: String,
    /// Table or chart view selection.
    #[serde(default = "default_data_view")]
    pub view: String,
    /// Saved table column and sort choices.
    #[serde(default)]
    pub table: TableSpec,
}
pub(crate) fn default_data_view() -> String {
    "table".into()
}
/// Saved table presentation choices.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSpec {
    /// Columns shown in the table; empty means all.
    #[serde(default)]
    pub visible_columns: Vec<String>,
    /// Column used for sorting, when set.
    #[serde(default)]
    pub sort_column: Option<String>,
    /// Whether the sort order is descending.
    #[serde(default)]
    pub descending: bool,
}
/// Chart type, axes, and title.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChartSpec {
    /// Chart variant.
    pub kind: String,
    /// Column for the horizontal axis.
    pub x: String,
    /// Column for the vertical axis.
    pub y: String,
    /// Optional chart title.
    #[serde(default)]
    pub title: Option<String>,
}
impl ArtifactPayload {
    /// Returns the payload's artifact kind.
    #[must_use]
    pub fn kind(&self) -> ArtifactKind {
        match self {
            Self::Docs(_) => ArtifactKind::Docs,
            Self::Slides(_) => ArtifactKind::Slides,
            Self::Sheets(_) => ArtifactKind::Sheets,
            Self::Design(_) => ArtifactKind::Design,
            Self::Data(_) => ArtifactKind::Data,
            Self::Text(_) => ArtifactKind::Text,
        }
    }
}
