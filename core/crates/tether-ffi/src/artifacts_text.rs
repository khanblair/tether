//! UniFFI operations for agent-created text artifacts.

use tether_artifacts::{
    Artifact, ArtifactError, ArtifactId, ArtifactKind, ArtifactPayload, ExportFormat, TextFormat,
    TextPayload, export_text_body,
};

use super::artifacts::{ArtifactRuntime, ArtifactRuntimeError};

/// A text artifact's body format at the platform boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ArtifactFormatView {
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

/// A loaded agent-created text artifact.
#[derive(Clone, Debug, uniffi::Record)]
pub struct TextArtifactView {
    /// Stable artifact ID.
    pub id: String,
    /// User-visible title.
    pub title: String,
    /// Body format.
    pub format: ArtifactFormatView,
    /// Optional source language.
    pub language: Option<String>,
    /// Text body.
    pub text: String,
    /// Current or requested version number.
    pub version: u64,
    /// Creation time in Unix seconds.
    pub created_at: u64,
    /// Save time in Unix seconds.
    pub updated_at: u64,
    /// Source project, when present.
    pub source_project_id: Option<String>,
    /// Source session, when present.
    pub source_session_id: Option<String>,
}

/// A compact text version entry.
#[derive(Clone, Debug, uniffi::Record)]
pub struct TextVersionView {
    /// Revision number.
    pub number: u64,
    /// Actor that saved the revision.
    pub author: String,
    /// Optional reason for the save.
    pub note: Option<String>,
    /// Save time in Unix seconds.
    pub saved_at: u64,
    /// UTF-8 byte size of the snapshot.
    pub bytes: u64,
}

#[uniffi::export]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI exported methods receive owned values"
)]
#[expect(
    clippy::too_many_arguments,
    reason = "UniFFI text creation matches the artifact metadata contract"
)]
impl ArtifactRuntime {
    /// Creates a version-one Text artifact.
    ///
    /// # Errors
    /// Returns an error when the author, title, format, body, or storage is invalid.
    pub fn create_text(
        &self,
        title: String,
        format: ArtifactFormatView,
        language: Option<String>,
        text: String,
        source_project_id: Option<String>,
        source_session_id: Option<String>,
        author: String,
    ) -> Result<TextArtifactView, ArtifactRuntimeError> {
        let author = parse_author(&author)?;
        let artifact = self
            .store
            .create_text(
                title,
                TextPayload {
                    format: format.into(),
                    language,
                    text,
                },
                source_project_id,
                source_session_id,
                author,
                None,
            )
            .map_err(map_error)?;
        text_view_from_artifact(artifact)
    }

    /// Loads the current Text artifact.
    ///
    /// # Errors
    /// Returns an error for an invalid ID, another artifact kind, or unavailable storage.
    pub fn get_text(&self, id: String) -> Result<TextArtifactView, ArtifactRuntimeError> {
        let artifact = self.store.get(&parse_id(&id)?).map_err(map_error)?;
        text_view_from_artifact(artifact)
    }

    /// Saves the next Text version with the existing format and language.
    ///
    /// # Errors
    /// Returns an error for an invalid author, stale version, invalid body, or unavailable storage.
    pub fn save_text(
        &self,
        id: String,
        expected_version: u64,
        text: String,
        author: String,
        note: Option<String>,
    ) -> Result<TextArtifactView, ArtifactRuntimeError> {
        let author = parse_author(&author)?;
        let artifact = self
            .store
            .save_text(
                &parse_id(&id)?,
                expected_version,
                text,
                author,
                note.as_deref(),
            )
            .map_err(map_error)?;
        text_view_from_artifact(artifact)
    }

    /// Renames a Text artifact without creating a new body version.
    ///
    /// # Errors
    /// Returns an error for an invalid title, stale version, wrong artifact kind, or unavailable
    /// storage.
    pub fn rename_text(
        &self,
        id: String,
        expected_version: u64,
        title: String,
    ) -> Result<TextArtifactView, ArtifactRuntimeError> {
        let artifact = self
            .store
            .rename(&parse_id(&id)?, expected_version, title)
            .map_err(map_error)?;
        text_view_from_artifact(artifact)
    }

    /// Lists retained Text versions newest first.
    ///
    /// # Errors
    /// Returns an error for an invalid ID, another artifact kind, or unavailable storage.
    pub fn text_versions(&self, id: String) -> Result<Vec<TextVersionView>, ArtifactRuntimeError> {
        self.store
            .text_versions(&parse_id(&id)?)
            .map(|versions| {
                versions
                    .into_iter()
                    .map(|version| TextVersionView {
                        number: version.number,
                        author: version.author,
                        note: version.note,
                        saved_at: version.saved_at,
                        bytes: version.bytes,
                    })
                    .collect()
            })
            .map_err(map_error)
    }

    /// Loads a retained Text version.
    ///
    /// # Errors
    /// Returns an error when the version was pruned, the ID is invalid, or the artifact is not
    /// Text.
    pub fn get_text_version(
        &self,
        id: String,
        number: u64,
    ) -> Result<TextArtifactView, ArtifactRuntimeError> {
        let id = parse_id(&id)?;
        let artifact = self.store.get(&id).map_err(map_error)?;
        let payload = self
            .store
            .text_at_revision(&id, number)
            .map_err(map_error)?;
        let updated_at = artifact
            .history
            .iter()
            .find(|revision| revision.number == number)
            .map(|revision| revision.updated_at)
            .ok_or(ArtifactRuntimeError::Invalid {
                reason: "The text version is no longer available.".into(),
            })?;
        text_view(artifact, payload, number, updated_at)
    }

    /// Restores a retained Text version as a new version.
    ///
    /// # Errors
    /// Returns an error when the version was pruned, the expected version is stale, or storage
    /// cannot write.
    pub fn restore_text_version(
        &self,
        id: String,
        number: u64,
        expected_version: u64,
    ) -> Result<TextArtifactView, ArtifactRuntimeError> {
        let artifact = self
            .store
            .restore_text(&parse_id(&id)?, number, expected_version)
            .map_err(map_error)?;
        text_view_from_artifact(artifact)
    }

    /// Exports the shown Text body without reading the stored current version.
    ///
    /// # Errors
    /// Returns an error when the extension is unknown, the body is invalid, or the formats do
    /// not match.
    pub fn export_body(
        &self,
        title: String,
        format: ArtifactFormatView,
        text: String,
        extension: String,
    ) -> Result<Vec<u8>, ArtifactRuntimeError> {
        export_text_body(&title, format.into(), &text, parse_format(&extension)?).map_err(map_error)
    }
}

pub(crate) fn format_view(format: TextFormat) -> ArtifactFormatView {
    format.into()
}

pub(crate) fn parse_format(value: &str) -> Result<ExportFormat, ArtifactRuntimeError> {
    match value.to_ascii_lowercase().as_str() {
        "markdown" | "md" => Ok(ExportFormat::Markdown),
        "docx" => Ok(ExportFormat::Docx),
        "pptx" => Ok(ExportFormat::Pptx),
        "html" => Ok(ExportFormat::Html),
        "pdf" => Ok(ExportFormat::Pdf),
        "pdf_deck" => Ok(ExportFormat::PdfDeck),
        "csv" => Ok(ExportFormat::Csv),
        "xlsx" => Ok(ExportFormat::Xlsx),
        "svg" => Ok(ExportFormat::Svg),
        "png" => Ok(ExportFormat::Png),
        "json" => Ok(ExportFormat::Json),
        "chart_image" => Ok(ExportFormat::ChartImage),
        "txt" => Ok(ExportFormat::Text),
        _ => Err(ArtifactRuntimeError::Invalid {
            reason: "The export format is unknown.".into(),
        }),
    }
}

impl From<ArtifactFormatView> for TextFormat {
    fn from(format: ArtifactFormatView) -> Self {
        match format {
            ArtifactFormatView::Document => Self::Document,
            ArtifactFormatView::Slides => Self::Slides,
            ArtifactFormatView::WebPage => Self::WebPage,
            ArtifactFormatView::Image => Self::Image,
            ArtifactFormatView::Code => Self::Code,
            ArtifactFormatView::Table => Self::Table,
        }
    }
}

impl From<TextFormat> for ArtifactFormatView {
    fn from(format: TextFormat) -> Self {
        match format {
            TextFormat::Document => Self::Document,
            TextFormat::Slides => Self::Slides,
            TextFormat::WebPage => Self::WebPage,
            TextFormat::Image => Self::Image,
            TextFormat::Code => Self::Code,
            TextFormat::Table => Self::Table,
        }
    }
}

fn text_view_from_artifact(artifact: Artifact) -> Result<TextArtifactView, ArtifactRuntimeError> {
    let version = artifact.revision;
    let updated_at = artifact.updated_at;
    let ArtifactPayload::Text(payload) = artifact.payload.clone() else {
        return Err(ArtifactRuntimeError::Invalid {
            reason: "The artifact is not a Text artifact.".into(),
        });
    };
    text_view(artifact, payload, version, updated_at)
}

fn text_view(
    artifact: Artifact,
    payload: TextPayload,
    version: u64,
    updated_at: u64,
) -> Result<TextArtifactView, ArtifactRuntimeError> {
    if artifact.kind != ArtifactKind::Text {
        return Err(ArtifactRuntimeError::Invalid {
            reason: "The artifact is not a Text artifact.".into(),
        });
    }
    Ok(TextArtifactView {
        id: artifact.id.to_string(),
        title: artifact.metadata.title,
        format: payload.format.into(),
        language: payload.language,
        text: payload.text,
        version,
        created_at: artifact.created_at,
        updated_at,
        source_project_id: artifact.metadata.source_project_id,
        source_session_id: artifact.metadata.source_session_id,
    })
}

fn parse_id(value: &str) -> Result<ArtifactId, ArtifactRuntimeError> {
    ArtifactId::parse(value).map_err(map_error)
}

fn parse_author(value: &str) -> Result<&str, ArtifactRuntimeError> {
    match value {
        "agent" | "you" | "restore" => Ok(value),
        _ => Err(ArtifactRuntimeError::Invalid {
            reason: "The author is not supported.".into(),
        }),
    }
}

pub(crate) fn map_error(error: ArtifactError) -> ArtifactRuntimeError {
    match error {
        ArtifactError::NotFound(_) => ArtifactRuntimeError::NotFound,
        ArtifactError::Conflict { .. } => ArtifactRuntimeError::Conflict,
        ArtifactError::Invalid(reason) => ArtifactRuntimeError::Invalid { reason },
        ArtifactError::Oversize { actual, maximum } => ArtifactRuntimeError::Invalid {
            reason: format!("The artifact is too large: {actual} bytes, the limit is {maximum}."),
        },
        ArtifactError::Io(_) | ArtifactError::Json(_) | ArtifactError::UnsupportedSchema { .. } => {
            ArtifactRuntimeError::Unavailable
        }
    }
}

#[cfg(test)]
#[path = "artifacts_text_tests.rs"]
mod tests;
