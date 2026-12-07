//! Durable, typed artifacts. The store is deliberately app-private: callers provide
//! the private directory and this crate never resolves paths outside it.

mod error;
mod export;
mod export_image;
mod export_pdf;
mod export_sheet;
mod formula;
mod model;
mod payload;
mod query;
mod store;
mod templates;
#[cfg(test)]
mod test_support;
#[cfg(test)]
#[path = "text_tests.rs"]
mod text_tests;
mod validate;

pub use error::ArtifactError;
pub use export::{ExportFormat, export};
pub use export_sheet::export_csv_sheet;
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
