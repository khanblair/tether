//! Typed artifact storage and export for Android.

use std::path::Path;
use std::sync::Arc;

use crate::artifacts_text::{ArtifactFormatView, format_view, map_error, parse_format};
use tether_artifacts::{
    Artifact, ArtifactId, ArtifactKind, ArtifactPayload, ArtifactStore, Metadata, evaluate_sheet,
    export, export_csv_sheet, filter_data, templates,
};

/// An artifact in a library list.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ArtifactSummaryView {
    /// Stable ID.
    pub id: String,
    /// One of docs, slides, sheets, design, or data.
    pub kind: String,
    /// Text format, or none for an editor artifact.
    pub format: Option<ArtifactFormatView>,
    /// User title.
    pub title: String,
    /// Optimistic revision.
    pub revision: u64,
    /// Update time in Unix seconds.
    pub updated_at_seconds: u64,
}

/// An artifact with a typed JSON payload at the platform boundary.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ArtifactView {
    /// Stable ID.
    pub id: String,
    /// One of docs, slides, sheets, design, or data.
    pub kind: String,
    /// User title.
    pub title: String,
    /// Optional summary or note.
    pub description: String,
    /// Tagged, validated payload JSON.
    pub payload_json: String,
    /// Optimistic revision.
    pub revision: u64,
    /// Creation time in Unix seconds.
    pub created_at_seconds: u64,
    /// Update time in Unix seconds.
    pub updated_at_seconds: u64,
    /// Source project, when this came from a project or session.
    pub source_project_id: Option<String>,
    /// Source session, when this came from a session.
    pub source_session_id: Option<String>,
}

/// A previewable template that creates an editable local copy.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ArtifactTemplateView {
    /// Stable catalog ID.
    pub id: String,
    /// Version of this bundled definition.
    pub version: u32,
    /// Artifact kind.
    pub kind: String,
    /// Suggested title.
    pub title: String,
    /// Short gallery description.
    pub description: String,
    /// Tagged, typed starter payload.
    pub payload_json: String,
}

/// An artifact operation failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum ArtifactRuntimeError {
    /// Input or export format was invalid.
    #[error("invalid artifact input: {reason}")]
    Invalid {
        /// Human-readable reason for rejecting the input.
        reason: String,
    },
    /// No artifact has the supplied ID.
    #[error("artifact not found")]
    NotFound,
    /// Another edit changed the revision first.
    #[error("artifact revision conflict")]
    Conflict,
    /// App-private storage could not read or write.
    #[error("artifact storage unavailable")]
    Unavailable,
}

/// The artifact library in app-private storage.
#[derive(uniffi::Object)]
pub struct ArtifactRuntime {
    pub(crate) store: ArtifactStore,
}

#[uniffi::export]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI exported methods receive owned values"
)]
#[expect(
    clippy::too_many_arguments,
    reason = "UniFFI create matches the artifact metadata contract"
)]
impl ArtifactRuntime {
    /// Opens app-private artifact storage.
    ///
    /// # Errors
    /// Returns an error if the directory or saved library is unavailable.
    #[uniffi::constructor]
    pub fn new(root: &str) -> Result<Arc<Self>, ArtifactRuntimeError> {
        let store = ArtifactStore::open(Path::new(root)).map_err(map_error)?;
        Ok(Arc::new(Self { store }))
    }

    /// Lists artifacts, optionally filtered by query and kind.
    ///
    /// # Errors
    /// Returns an error when the kind is unknown or storage cannot read.
    pub fn list(
        &self,
        query: Option<String>,
        kind: Option<String>,
    ) -> Result<Vec<ArtifactSummaryView>, ArtifactRuntimeError> {
        let kind = kind.as_deref().map(parse_kind).transpose()?;
        let rows = if let Some(query) = query.filter(|value| !value.trim().is_empty()) {
            self.store.search(&query)
        } else {
            self.store.list(None)
        }
        .map_err(map_error)?;
        let mut rows: Vec<_> = rows
            .into_iter()
            .filter(|row| kind.is_none_or(|wanted| row.kind == wanted))
            .map(|row| ArtifactSummaryView {
                id: row.id.to_string(),
                kind: kind_name(row.kind).to_owned(),
                title: row.title,
                format: row.format.map(format_view),
                revision: row.revision,
                updated_at_seconds: row.updated_at,
            })
            .collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row.updated_at_seconds));
        Ok(rows)
    }

    /// Loads one saved artifact.
    ///
    /// # Errors
    /// Returns an error for an invalid ID or unavailable artifact.
    pub fn get(&self, id: String) -> Result<ArtifactView, ArtifactRuntimeError> {
        artifact_view(self.store.get(&parse_id(&id)?).map_err(map_error)?)
    }

    /// Creates a new artifact from a typed payload.
    ///
    /// # Errors
    /// Returns an error when the kind, title, payload, or storage is invalid.
    pub fn create(
        &self,
        kind: String,
        title: String,
        payload_json: String,
        source_project_id: Option<String>,
        source_session_id: Option<String>,
    ) -> Result<ArtifactView, ArtifactRuntimeError> {
        let payload = parse_payload(&payload_json)?;
        let metadata = Metadata {
            title,
            source_project_id,
            source_session_id,
            ..Metadata::default()
        };
        artifact_view(
            self.store
                .create(parse_kind(&kind)?, metadata, payload)
                .map_err(map_error)?,
        )
    }

    /// Saves a revision, preserving the artifact's source links.
    ///
    /// # Errors
    /// Returns an error when the revision is stale or the payload is invalid.
    pub fn save(
        &self,
        id: String,
        expected_revision: u64,
        title: String,
        payload_json: String,
    ) -> Result<ArtifactView, ArtifactRuntimeError> {
        let id = parse_id(&id)?;
        let mut metadata = self.store.get(&id).map_err(map_error)?.metadata;
        metadata.title = title;
        artifact_view(
            self.store
                .save(
                    &id,
                    expected_revision,
                    metadata,
                    parse_payload(&payload_json)?,
                )
                .map_err(map_error)?,
        )
    }

    /// Makes a separately editable copy.
    ///
    /// # Errors
    /// Returns an error when the source cannot be read or storage cannot write.
    pub fn duplicate(&self, id: String) -> Result<ArtifactView, ArtifactRuntimeError> {
        artifact_view(
            self.store
                .duplicate(&parse_id(&id)?, None)
                .map_err(map_error)?,
        )
    }

    /// Deletes one artifact after Android confirms the action.
    ///
    /// # Errors
    /// Returns an error when the ID is unknown or storage cannot write.
    pub fn delete(&self, id: String) -> Result<(), ArtifactRuntimeError> {
        self.store.delete(&parse_id(&id)?).map_err(map_error)
    }

    /// Exports bytes in the requested portable format.
    ///
    /// # Errors
    /// Returns an error when the format is unsupported or the artifact is unavailable.
    pub fn export(&self, id: String, format: String) -> Result<Vec<u8>, ArtifactRuntimeError> {
        let artifact = self.store.get(&parse_id(&id)?).map_err(map_error)?;
        export(&artifact, parse_format(&format)?).map_err(map_error)
    }

    /// Exports the selected workbook sheet as CSV.
    ///
    /// # Errors
    /// Returns an error for an invalid sheet index or unavailable artifact.
    pub fn export_csv_sheet(
        &self,
        id: String,
        sheet_index: u32,
    ) -> Result<Vec<u8>, ArtifactRuntimeError> {
        let artifact = self.store.get(&parse_id(&id)?).map_err(map_error)?;
        export_csv_sheet(
            &artifact,
            usize::try_from(sheet_index).map_err(|_| ArtifactRuntimeError::Invalid {
                reason: "The sheet index is out of range.".into(),
            })?,
        )
        .map_err(map_error)
    }

    /// Returns the ten editable local starter templates.
    #[must_use]
    pub fn templates(&self) -> Vec<ArtifactTemplateView> {
        templates()
            .into_iter()
            .map(|item| ArtifactTemplateView {
                id: item.id.to_owned(),
                version: item.version,
                kind: kind_name(item.kind).to_owned(),
                title: item.name.to_owned(),
                description: item.description.to_owned(),
                payload_json: item.payload_json,
            })
            .collect()
    }

    /// Creates an editable copy of a starter template.
    ///
    /// # Errors
    /// Returns an error when the template ID is unknown or storage cannot write.
    pub fn create_from_template(
        &self,
        template_id: String,
    ) -> Result<ArtifactView, ArtifactRuntimeError> {
        artifact_view(
            self.store
                .create_from_template(&template_id, None)
                .map_err(map_error)?,
        )
    }

    /// Evaluates a sheet's bounded formulas and returns a JSON cell grid.
    ///
    /// # Errors
    /// Returns an error for an invalid sheet index or formula.
    pub fn evaluate_sheet(
        &self,
        id: String,
        sheet_index: u32,
    ) -> Result<String, ArtifactRuntimeError> {
        let artifact = self.store.get(&parse_id(&id)?).map_err(map_error)?;
        let ArtifactPayload::Sheets(payload) = artifact.payload else {
            return Err(ArtifactRuntimeError::Invalid {
                reason: "The artifact is not a Sheets artifact.".into(),
            });
        };
        let index = usize::try_from(sheet_index).map_err(|_| ArtifactRuntimeError::Invalid {
            reason: "The sheet index is out of range.".into(),
        })?;
        let sheet = payload
            .sheets
            .get(index)
            .ok_or(ArtifactRuntimeError::Invalid {
                reason: "The sheet index is out of range.".into(),
            })?;
        let cells = evaluate_sheet(sheet).map_err(map_error)?;
        serde_json::to_string(&cells).map_err(|_| ArtifactRuntimeError::Unavailable)
    }

    /// Filters a data artifact with a bounded read-only query and result count.
    ///
    /// # Errors
    /// Returns an error for an invalid query or an artifact of another kind.
    pub fn filter_data(
        &self,
        id: String,
        query: String,
        limit: u32,
    ) -> Result<String, ArtifactRuntimeError> {
        let artifact = self.store.get(&parse_id(&id)?).map_err(map_error)?;
        let ArtifactPayload::Data(payload) = artifact.payload else {
            return Err(ArtifactRuntimeError::Invalid {
                reason: "The artifact is not a Data artifact.".into(),
            });
        };
        let limit = usize::try_from(limit).map_err(|_| ArtifactRuntimeError::Invalid {
            reason: "The result limit is out of range.".into(),
        })?;
        let filtered = filter_data(&payload, &query, limit).map_err(map_error)?;
        serde_json::to_string(&ArtifactPayload::Data(filtered))
            .map_err(|_| ArtifactRuntimeError::Unavailable)
    }
}

fn artifact_view(artifact: Artifact) -> Result<ArtifactView, ArtifactRuntimeError> {
    Ok(ArtifactView {
        id: artifact.id.to_string(),
        kind: kind_name(artifact.kind).to_owned(),
        title: artifact.metadata.title,
        description: artifact.metadata.description,
        payload_json: serde_json::to_string(&artifact.payload)
            .map_err(|_| ArtifactRuntimeError::Unavailable)?,
        revision: artifact.revision,
        created_at_seconds: artifact.created_at,
        updated_at_seconds: artifact.updated_at,
        source_project_id: artifact.metadata.source_project_id,
        source_session_id: artifact.metadata.source_session_id,
    })
}

fn parse_id(value: &str) -> Result<ArtifactId, ArtifactRuntimeError> {
    ArtifactId::parse(value).map_err(map_error)
}

fn parse_payload(value: &str) -> Result<ArtifactPayload, ArtifactRuntimeError> {
    serde_json::from_str(value).map_err(|_| ArtifactRuntimeError::Invalid {
        reason: "The payload is not valid JSON.".into(),
    })
}

fn parse_kind(value: &str) -> Result<ArtifactKind, ArtifactRuntimeError> {
    match value.to_ascii_lowercase().as_str() {
        "docs" => Ok(ArtifactKind::Docs),
        "slides" => Ok(ArtifactKind::Slides),
        "sheets" => Ok(ArtifactKind::Sheets),
        "design" => Ok(ArtifactKind::Design),
        "data" => Ok(ArtifactKind::Data),
        "text" => Ok(ArtifactKind::Text),
        _ => Err(ArtifactRuntimeError::Invalid {
            reason: "The artifact kind is unknown.".into(),
        }),
    }
}

const fn kind_name(kind: ArtifactKind) -> &'static str {
    match kind {
        ArtifactKind::Docs => "docs",
        ArtifactKind::Slides => "slides",
        ArtifactKind::Sheets => "sheets",
        ArtifactKind::Design => "design",
        ArtifactKind::Data => "data",
        ArtifactKind::Text => "text",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifact_runtime_templates_create_edit_and_export() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = ArtifactRuntime::new(dir.path().to_str().unwrap()).unwrap();
        let catalog = runtime.templates();
        assert_eq!(catalog.len(), 10);
        assert!(catalog.iter().all(|item| item.version == 1));
        assert!(catalog.iter().all(|item| !item.payload_json.is_empty()));
        let created = runtime
            .create_from_template("docs-project-brief".to_owned())
            .unwrap();
        assert_eq!(created.kind, "docs");
        assert_eq!(runtime.list(None, Some("docs".into())).unwrap().len(), 1);
        let saved = runtime
            .save(
                created.id.clone(),
                created.revision,
                "Edited brief".into(),
                created.payload_json.clone(),
            )
            .unwrap();
        assert_eq!(saved.revision, created.revision + 1);
        assert!(matches!(
            runtime.save(
                created.id.clone(),
                created.revision,
                "Stale".into(),
                created.payload_json
            ),
            Err(ArtifactRuntimeError::Conflict)
        ));
        assert!(
            runtime
                .export(created.id, "pdf".into())
                .unwrap()
                .starts_with(b"%PDF")
        );
    }

    #[test]
    fn artifact_runtime_round_trips_all_types_and_source_links() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_str().unwrap();
        let runtime = ArtifactRuntime::new(path).unwrap();
        let templates = runtime.templates();
        let mut ids = Vec::new();
        for kind in ["docs", "slides", "sheets", "design", "data"] {
            let template = templates.iter().find(|item| item.kind == kind).unwrap();
            let created = runtime
                .create(
                    kind.into(),
                    format!("New {kind}"),
                    template.payload_json.clone(),
                    Some("project-1".into()),
                    Some("session-1".into()),
                )
                .unwrap();
            let saved = runtime
                .save(
                    created.id.clone(),
                    created.revision,
                    format!("Edited {kind}"),
                    created.payload_json.clone(),
                )
                .unwrap();
            assert_eq!(saved.revision, 2);
            ids.push((created.id, kind.to_owned()));
        }
        drop(runtime);
        let reopened = ArtifactRuntime::new(path).unwrap();
        for (id, kind) in ids {
            let saved = reopened.get(id.clone()).unwrap();
            assert_eq!(saved.kind, kind);
            assert_eq!(saved.source_project_id.as_deref(), Some("project-1"));
            assert_eq!(saved.source_session_id.as_deref(), Some("session-1"));
            let copy = reopened.duplicate(id.clone()).unwrap();
            assert_ne!(copy.id, id);
            reopened.delete(id.clone()).unwrap();
            assert!(matches!(
                reopened.get(id),
                Err(ArtifactRuntimeError::NotFound)
            ));
            assert_eq!(reopened.get(copy.id).unwrap().revision, 1);
        }
    }

    #[test]
    fn artifact_runtime_rename_of_old_kind_adds_a_revision() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = ArtifactRuntime::new(dir.path().to_str().unwrap()).unwrap();
        let template = runtime
            .templates()
            .into_iter()
            .find(|item| item.kind == "docs")
            .unwrap();
        let created = runtime
            .create(
                "docs".into(),
                "Original".into(),
                template.payload_json,
                None,
                None,
            )
            .unwrap();

        let renamed = runtime
            .store
            .rename(
                &ArtifactId::parse(&created.id).unwrap(),
                created.revision,
                "Renamed",
            )
            .unwrap();

        assert_eq!(renamed.revision, created.revision + 1);
    }
}
