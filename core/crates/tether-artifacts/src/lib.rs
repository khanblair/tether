//! Durable, typed artifacts. The store is deliberately app-private: callers provide
//! the private directory and this crate never resolves paths outside it.

mod csv_read;
#[cfg(test)]
#[path = "csv_read_tests.rs"]
mod csv_read_tests;
mod deck;
mod docx_body;
mod docx_parts;
#[cfg(test)]
#[path = "docx_tests.rs"]
pub(crate) mod docx_tests;
mod error;
mod export;
mod export_docx;
mod export_formula;
#[cfg(test)]
#[path = "export_formula_tests.rs"]
mod export_formula_tests;
mod export_image;
mod export_pdf;
mod export_pptx;
mod export_sheet;
mod export_table_xlsx;
#[cfg(test)]
#[path = "export_table_xlsx_tests.rs"]
mod export_table_xlsx_tests;
mod formula;
mod md_blocks;
mod md_inline;
#[cfg(test)]
#[path = "md_inline_tests.rs"]
#[expect(clippy::assert_is_empty, reason = "These are existing parser tests.")]
#[expect(
    clippy::let_underscore_must_use,
    reason = "These are existing parser smoke tests."
)]
mod md_inline_tests;
mod md_scan;
mod model;
mod ooxml;
mod payload;
mod pptx_parts;
mod pptx_slide;
#[cfg(test)]
#[path = "pptx_tests.rs"]
mod pptx_tests;
mod pptx_theme;
mod query;
mod store;
mod templates;
#[cfg(test)]
mod test_support;
#[cfg(test)]
#[path = "text_tests.rs"]
mod text_tests;
mod validate;

pub use deck::{DeckSlide, SlideLayout, parse_deck};
pub use error::ArtifactError;
pub use export::{ExportFormat, export, export_text_body};
pub use export_sheet::export_csv_sheet;
pub use md_blocks::{Block, parse_blocks};
pub use md_inline::{Inline, parse_inlines};
pub use model::{
    Artifact, ArtifactId, ArtifactKind, ArtifactSummary, Metadata, Revision, SourceLink,
    TextVersion,
};
pub use payload::{
    ArtifactPayload, CellFormat, ChartSpec, DataPayload, DesignElement, DesignPayload, DocBlock,
    DocPayload, Formula, Sheet, SheetsPayload, Slide, SlidesPayload, TableSpec, TextFormat,
    TextPayload, evaluate_sheet,
};
pub use query::filter_data;
pub use store::ArtifactStore;
pub use templates::{ArtifactTemplate, starter_templates, template_payload, templates};
