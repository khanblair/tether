use serde::{Deserialize, Serialize};

use crate::error::ArtifactError;
use crate::model::{Artifact, ArtifactKind, Metadata};
use crate::payload::{
    ArtifactPayload, ChartSpec, DataPayload, DesignElement, DesignPayload, DocBlock, DocPayload,
    Sheet, SheetsPayload, Slide, SlidesPayload, TableSpec,
};
use crate::store::ArtifactStore;

/// Returns the kind and ID of each bundled starter.
#[must_use]
pub fn starter_templates() -> Vec<(ArtifactKind, &'static str)> {
    vec![
        (ArtifactKind::Docs, "Project brief"),
        (ArtifactKind::Docs, "Meeting notes"),
        (ArtifactKind::Slides, "Pitch deck"),
        (ArtifactKind::Slides, "Project update"),
        (ArtifactKind::Sheets, "Budget"),
        (ArtifactKind::Sheets, "Task tracker"),
        (ArtifactKind::Design, "Wireframe"),
        (ArtifactKind::Design, "Poster"),
        (ArtifactKind::Data, "Dataset"),
        (ArtifactKind::Data, "Chart report"),
    ]
}

/// A versioned editable starter definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactTemplate {
    /// Stable catalog ID.
    pub id: &'static str,
    /// Definition version.
    pub version: u32,
    /// Editor type.
    pub kind: ArtifactKind,
    /// Suggested title.
    pub name: &'static str,
    /// Gallery description.
    pub description: &'static str,
    /// Tagged starter payload.
    pub payload_json: String,
}
/// Returns the ten versioned starter definitions.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "the ten catalog entries remain explicit and auditable"
)]
pub fn templates() -> Vec<ArtifactTemplate> {
    [
        (
            "docs-project-brief",
            ArtifactKind::Docs,
            "Project brief",
            "A concise project brief.",
        ),
        (
            "docs-meeting-notes",
            ArtifactKind::Docs,
            "Meeting notes",
            "Capture attendees, decisions, and actions.",
        ),
        (
            "slides-product-pitch",
            ArtifactKind::Slides,
            "Product pitch",
            "A compact product pitch deck.",
        ),
        (
            "slides-technical-walkthrough",
            ArtifactKind::Slides,
            "Technical walkthrough",
            "Explain architecture and tradeoffs.",
        ),
        (
            "sheets-budget-tracker",
            ArtifactKind::Sheets,
            "Budget tracker",
            "Track planned and actual costs.",
        ),
        (
            "sheets-test-matrix",
            ArtifactKind::Sheets,
            "Test matrix",
            "Track test cases and outcomes.",
        ),
        (
            "design-app-screen-wireframe",
            ArtifactKind::Design,
            "App screen wireframe",
            "A basic app screen canvas.",
        ),
        (
            "design-social-launch-card",
            ArtifactKind::Design,
            "Social launch card",
            "A shareable launch-card canvas.",
        ),
        (
            "data-dataset-explorer",
            ArtifactKind::Data,
            "Dataset explorer",
            "Explore bounded tabular data.",
        ),
        (
            "data-metrics-dashboard",
            ArtifactKind::Data,
            "Metrics dashboard",
            "A metrics table with chart configuration.",
        ),
    ]
    .into_iter()
    .map(|(id, kind, name, description)| ArtifactTemplate {
        id,
        version: 1,
        kind,
        name,
        description,
        payload_json: serde_json::to_string(&template_payload(id)).unwrap_or_default(),
    })
    .collect()
}
/// Builds the typed payload for a catalog ID.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "starter payloads are kept together with their catalog IDs"
)]
pub fn template_payload(id: &str) -> ArtifactPayload {
    let title = id.replace('-', " ");
    match id {
        "docs-project-brief" => ArtifactPayload::Docs(DocPayload {
            blocks: vec![
                DocBlock::Heading {
                    level: 1,
                    text: title,
                },
                DocBlock::Table {
                    headers: vec!["Goal".into(), "Owner".into()],
                    rows: vec![vec![String::new(), String::new()]],
                },
            ],
        }),
        "docs-meeting-notes" => ArtifactPayload::Docs(DocPayload {
            blocks: vec![
                DocBlock::Heading {
                    level: 1,
                    text: title,
                },
                DocBlock::Bullet {
                    text: "Attendees".into(),
                },
                DocBlock::Bullet {
                    text: "Decisions".into(),
                },
            ],
        }),
        "slides-product-pitch" | "slides-technical-walkthrough" => {
            ArtifactPayload::Slides(SlidesPayload {
                slides: vec![Slide {
                    id: "slide-1".into(),
                    title,
                    body: vec!["Context".into(), "Solution".into()],
                    notes: String::new(),
                    elements: vec![],
                }],
            })
        }
        "sheets-budget-tracker" | "sheets-test-matrix" => ArtifactPayload::Sheets(SheetsPayload {
            sheets: vec![Sheet {
                name: title,
                rows: vec![vec!["Item".into(), "Status".into()]],
                formulas: vec![],
                cell_formats: vec![],
            }],
        }),
        "design-app-screen-wireframe" | "design-social-launch-card" => {
            ArtifactPayload::Design(DesignPayload {
                width: 1200,
                height: 800,
                elements: vec![DesignElement {
                    id: "background".into(),
                    kind: "rect".into(),
                    x: 0.,
                    y: 0.,
                    width: 1200.,
                    height: 800.,
                    text: None,
                    fill: Some("#ffffff".into()),
                    path: None,
                    source: None,
                }],
            })
        }
        "data-dataset-explorer" | "data-metrics-dashboard" => ArtifactPayload::Data(DataPayload {
            columns: vec!["label".into(), "value".into()],
            rows: vec![],
            chart: Some(ChartSpec {
                kind: "bar".into(),
                x: "label".into(),
                y: "value".into(),
                title: Some(title),
            }),
            query: String::new(),
            view: if id == "data-metrics-dashboard" {
                "chart"
            } else {
                "table"
            }
            .into(),
            table: TableSpec::default(),
        }),
        _ => ArtifactPayload::Docs(DocPayload {
            blocks: vec![DocBlock::Paragraph {
                text: "Template not found".into(),
            }],
        }),
    }
}
impl ArtifactStore {
    /// Copies a bundled starter into an independent artifact.
    ///
    /// # Errors
    /// Returns an error when the catalog ID is unknown or storage fails.
    pub fn create_from_template(
        &self,
        id: &str,
        title: Option<String>,
    ) -> Result<Artifact, ArtifactError> {
        let t = templates()
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| ArtifactError::NotFound(id.into()))?;
        let name = title.unwrap_or_else(|| t.name.into());
        self.create(
            t.kind,
            Metadata {
                title: name,
                ..Default::default()
            },
            template_payload(id),
        )
    }
}

#[cfg(test)]
#[path = "templates_tests.rs"]
mod tests;
