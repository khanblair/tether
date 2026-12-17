//! Artifact tool source backed by the app-private artifact library.

use std::sync::Arc;

use tether_artifacts::{
    Artifact, ArtifactError, ArtifactId, ArtifactPayload, ArtifactStore, TextFormat, TextPayload,
};
use tether_engine::{
    ArtifactInfo, ArtifactSource, ArtifactText, ArtifactToolError, ArtifactTools, NewArtifact,
    ToolHandler,
};
use tether_store::SessionRecord;

use super::{SessionRuntimeError, open::ToolWiring};

/// Implements the engine artifact seam with the shared app artifact store.
pub(crate) struct StoreArtifactSource {
    store: ArtifactStore,
}

impl StoreArtifactSource {
    /// Creates a source over one opened artifact library.
    #[must_use]
    pub(crate) fn new(store: ArtifactStore) -> Self {
        Self { store }
    }
}

impl ArtifactSource for StoreArtifactSource {
    fn create(&self, new: NewArtifact) -> Result<ArtifactInfo, ArtifactToolError> {
        let format = text_format(&new.format)?;
        let artifact = self
            .store
            .create_text(
                new.title,
                TextPayload {
                    format,
                    language: new.language,
                    text: new.text,
                },
                Some(new.project_id),
                Some(new.session_id),
                "agent",
                None,
            )
            .map_err(map_error)?;
        info_from_artifact(&artifact)
    }

    fn update(
        &self,
        id: &str,
        expected_version: u64,
        text: &str,
        note: Option<&str>,
    ) -> Result<ArtifactInfo, ArtifactToolError> {
        let artifact = self
            .store
            .save_text(
                &ArtifactId::parse(id).map_err(map_error)?,
                expected_version,
                text.to_owned(),
                "agent",
                note,
            )
            .map_err(map_error)?;
        info_from_artifact(&artifact)
    }

    fn read(&self, id: &str) -> Result<ArtifactText, ArtifactToolError> {
        let artifact = self
            .store
            .get(&ArtifactId::parse(id).map_err(map_error)?)
            .map_err(map_error)?;
        let info = info_from_artifact(&artifact)?;
        let ArtifactPayload::Text(payload) = artifact.payload else {
            return Err(ArtifactToolError::Invalid(
                "The artifact is not a Text artifact.".into(),
            ));
        };
        Ok(ArtifactText {
            info,
            language: payload.language,
            text: payload.text,
        })
    }
}

/// Builds the artifact handler for one opened session.
pub(super) fn handler(
    wiring: &ToolWiring<'_>,
    session: &SessionRecord,
) -> Result<Arc<dyn ToolHandler>, SessionRuntimeError> {
    let root = wiring
        .root
        .parent()
        .ok_or(SessionRuntimeError::Unavailable)?
        .join("artifacts");
    // files_root points at the databases folder on Android. The artifact library is
    // <filesDir>/artifacts, so it follows the parent of the workspaces root instead.
    let store = ArtifactStore::open(root).map_err(|_| SessionRuntimeError::Unavailable)?;
    Ok(Arc::new(ArtifactTools::new(
        Arc::new(StoreArtifactSource::new(store)),
        session.project_id.as_str().to_owned(),
        session.id.as_str().to_owned(),
    )))
}

fn text_format(value: &str) -> Result<TextFormat, ArtifactToolError> {
    match value {
        "document" => Ok(TextFormat::Document),
        "slides" => Ok(TextFormat::Slides),
        "webpage" => Ok(TextFormat::WebPage),
        "image" => Ok(TextFormat::Image),
        "code" => Ok(TextFormat::Code),
        "table" => Ok(TextFormat::Table),
        _ => Err(ArtifactToolError::Invalid("unknown artifact format".into())),
    }
}

fn info_from_artifact(artifact: &Artifact) -> Result<ArtifactInfo, ArtifactToolError> {
    let format = match &artifact.payload {
        ArtifactPayload::Text(payload) => format_name(payload.format),
        _ => {
            return Err(ArtifactToolError::Invalid(
                "The artifact is not a Text artifact.".into(),
            ));
        }
    };
    Ok(ArtifactInfo {
        id: artifact.id.to_string(),
        title: artifact.metadata.title.clone(),
        format: format.into(),
        version: artifact.revision,
    })
}

const fn format_name(format: TextFormat) -> &'static str {
    match format {
        TextFormat::Document => "document",
        TextFormat::Slides => "slides",
        TextFormat::WebPage => "webpage",
        TextFormat::Image => "image",
        TextFormat::Code => "code",
        TextFormat::Table => "table",
    }
}

fn map_error(error: ArtifactError) -> ArtifactToolError {
    match error {
        ArtifactError::Invalid(message) => ArtifactToolError::Invalid(message),
        ArtifactError::Conflict { current, .. } => ArtifactToolError::Conflict {
            current_version: current,
        },
        ArtifactError::NotFound(_) => ArtifactToolError::NotFound,
        ArtifactError::Io(_) | ArtifactError::Json(_) | ArtifactError::UnsupportedSchema { .. } => {
            ArtifactToolError::Unavailable
        }
        ArtifactError::Oversize { actual, maximum } => ArtifactToolError::Invalid(format!(
            "The artifact is too large: {actual} bytes, the limit is {maximum}."
        )),
    }
}

#[cfg(test)]
#[path = "artifact_source_tests.rs"]
mod tests;
