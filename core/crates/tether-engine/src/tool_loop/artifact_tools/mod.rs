//! Agent tools for creating, updating, and reading app-private artifacts.

use std::sync::Arc;

use serde_json::{Value, json};
use tether_providers::{BoxFuture, ToolSpec};

use super::registry::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler, ToolOutput};
use crate::permissions::Effect;

const MAX_TITLE_CHARS: usize = 120;
const MAX_NOTE_CHARS: usize = 120;
const MAX_LANGUAGE_CHARS: usize = 32;
const MAX_BODY_BYTES: usize = 5 * 1024 * 1024;
const CREATE_TOOL: &str = "artifact_create";
const UPDATE_TOOL: &str = "artifact_update";
const READ_TOOL: &str = "artifact_read";

mod read;
mod schema;
use schema::{create_schema, read_schema, update_schema};

/// What the artifact tools need from the library. The app implements it over the artifact store.
pub trait ArtifactSource: Send + Sync {
    /// Creates a new artifact.
    ///
    /// # Errors
    /// Returns a source error when the artifact cannot be created.
    fn create(&self, new: NewArtifact) -> Result<ArtifactInfo, ArtifactToolError>;
    /// Saves a new body when the caller has the current version.
    ///
    /// # Errors
    /// Returns a source error when the artifact is invalid, missing, unavailable, or stale.
    fn update(
        &self,
        id: &str,
        expected_version: u64,
        text: &str,
        note: Option<&str>,
    ) -> Result<ArtifactInfo, ArtifactToolError>;
    /// Reads the current artifact body and metadata.
    ///
    /// # Errors
    /// Returns a source error when the artifact is missing or unavailable.
    fn read(&self, id: &str) -> Result<ArtifactText, ArtifactToolError>;
}

/// The input needed to create an artifact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewArtifact {
    /// User-visible title.
    pub title: String,
    /// Lowercase wire format name.
    pub format: String,
    /// Source language for code artifacts.
    pub language: Option<String>,
    /// Complete artifact body.
    pub text: String,
    /// Project that owns the artifact.
    pub project_id: String,
    /// Session that created the artifact.
    pub session_id: String,
}

/// Artifact metadata returned by a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactInfo {
    /// Stable artifact identifier.
    pub id: String,
    /// User-visible title.
    pub title: String,
    /// Lowercase wire format name.
    pub format: String,
    /// Current optimistic version.
    pub version: u64,
}

/// An artifact's metadata and current body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactText {
    /// Artifact metadata.
    pub info: ArtifactInfo,
    /// Source language for code artifacts.
    pub language: Option<String>,
    /// Complete artifact body.
    pub text: String,
}

/// An error returned by an artifact source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactToolError {
    /// The request or body is invalid.
    Invalid(String),
    /// The requested artifact does not exist.
    NotFound,
    /// The caller tried to save an old version.
    Conflict {
        /// Version currently saved by the person or another agent call.
        current_version: u64,
    },
    /// The artifact library could not be read or written.
    Unavailable,
}

/// Creates the artifact tools for one project session.
pub struct ArtifactTools {
    source: Arc<dyn ArtifactSource>,
    project_id: String,
    session_id: String,
}

impl ArtifactTools {
    /// Creates an artifact handler bound to one project and session.
    #[must_use]
    pub fn new(source: Arc<dyn ArtifactSource>, project_id: String, session_id: String) -> Self {
        Self {
            source,
            project_id,
            session_id,
        }
    }
}

impl ToolHandler for ArtifactTools {
    fn specs(&self) -> Vec<ToolSpec> {
        vec![
            ToolSpec {
                name: CREATE_TOOL.into(),
                description: "Make a document, slide deck, web page, SVG image, code file, or table the person can open, read, copy, and export. Use it when the person asks for a document, deck, presentation, page, image, code file, spreadsheet, or table they will keep, instead of pasting it in your reply. Do not use it to copy files from the working folder or as a stand-in for an app preview. document is Markdown. slides is a Markdown deck: slides split by a line that holds only ---; the first # or ## line of a slide is its title; then use paragraphs and bullets, with about six bullets a slide. webpage is one self-contained HTML file with inline CSS and JS and no network calls. image is one SVG with a viewBox and no scripts. code is one file, with language. table is CSV with a header row. For a Word, PowerPoint, Excel, or PDF file make a document, slides, or table artifact: the person gets the file with Export in the viewer, as Word or PDF from a document, PowerPoint or PDF from slides, and Excel from a table. The body is at most 5 MiB and should be as short as the job needs.".into(),
                input_schema_json: create_schema().to_string(),
            },
            ToolSpec {
                name: UPDATE_TOOL.into(),
                description: "Replace an artifact with a complete new body. Call artifact_read first if the person may have edited it, then use the version you last read or wrote. Keep the person's changes when a conflict is returned.".into(),
                input_schema_json: update_schema().to_string(),
            },
            ToolSpec {
                name: READ_TOOL.into(),
                description: "Returns up to 64 KiB of the body per call. When next_offset is not null, call again with offset set to next_offset until it is null. artifact_update needs the whole new body, so read all of it first.".into(),
                input_schema_json: read_schema().to_string(),
            },
        ]
    }

    fn prepare(
        &self,
        name: &str,
        args_json: &str,
        _context: &PrepareContext<'_>,
    ) -> Result<PreparedCall, String> {
        let value = object(args_json)?;
        let target = match name {
            CREATE_TOOL => prepare_create(&value)?,
            UPDATE_TOOL => prepare_update(&value)?,
            READ_TOOL => prepare_read(&value)?,
            _ => return Err("unknown tool".into()),
        };
        Ok(PreparedCall {
            tool: name.into(),
            effect: if name == READ_TOOL {
                Effect::Read
            } else {
                Effect::Internal
            },
            target,
            executor: None,
            payload: value,
        })
    }

    fn execute<'a>(
        &'a self,
        call: PreparedCall,
        _context: ExecuteContext<'a>,
    ) -> BoxFuture<'a, Result<ToolOutput, String>> {
        Box::pin(async move { self.execute_call(&call) })
    }

    fn result_limit(&self, tool: &str) -> Option<usize> {
        (tool == READ_TOOL).then_some(262_144)
    }
}

impl ArtifactTools {
    fn execute_call(&self, call: &PreparedCall) -> Result<ToolOutput, String> {
        match call.tool.as_str() {
            CREATE_TOOL => self.execute_create(&call.payload),
            UPDATE_TOOL => self.execute_update(&call.payload),
            READ_TOOL => self.execute_read(&call.payload),
            _ => Err("unknown tool".into()),
        }
    }

    fn execute_create(&self, value: &Value) -> Result<ToolOutput, String> {
        let result = self.source.create(NewArtifact {
            title: required_string(value, "title")?.to_owned(),
            format: required_string(value, "format")?.to_owned(),
            language: code_language(value)?,
            text: required_string(value, "content")?.to_owned(),
            project_id: self.project_id.clone(),
            session_id: self.session_id.clone(),
        });
        result.map_or_else(map_source_error, |info| success_json(&info).map(output))
    }

    fn execute_update(&self, value: &Value) -> Result<ToolOutput, String> {
        let note = optional_string(value, "note")?;
        let result = self.source.update(
            required_string(value, "id")?,
            required_version(value)?,
            required_string(value, "content")?,
            note.as_deref(),
        );
        result.map_or_else(map_source_error, |info| success_json(&info).map(output))
    }

    fn execute_read(&self, value: &Value) -> Result<ToolOutput, String> {
        let result = self.source.read(required_string(value, "id")?);
        result.map_or_else(map_source_error, |artifact| {
            read::read_json(artifact, value)
        })
    }
}

fn prepare_create(value: &Value) -> Result<String, String> {
    reject_unknown(value, &["title", "format", "language", "content"])?;
    let title = required_string(value, "title")?;
    validate_title(title)?;
    let format = required_string(value, "format")?;
    validate_format(format)?;
    validate_language(optional_string(value, "language")?.as_deref())?;
    let _ = required_string(value, "content")?;
    Ok(format!("artifact: {title}"))
}

fn prepare_update(value: &Value) -> Result<String, String> {
    reject_unknown(value, &["id", "content", "expected_version", "note"])?;
    let id = required_string(value, "id")?;
    validate_identifier(id)?;
    let _ = required_string(value, "content")?;
    let _ = required_version(value)?;
    if let Some(note) = optional_string(value, "note")? {
        validate_note(&note)?;
    }
    Ok(format!("artifact: {id}"))
}

fn prepare_read(value: &Value) -> Result<String, String> {
    reject_unknown(value, &["id", "offset", "limit"])?;
    let id = required_string(value, "id")?;
    validate_identifier(id)?;
    read::validate(value)?;
    Ok(format!("artifact: {id}"))
}

fn object(args_json: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(args_json).map_err(|_| "invalid JSON arguments")?;
    if value.is_object() {
        Ok(value)
    } else {
        Err("tool arguments must be an object".into())
    }
}

fn reject_unknown(value: &Value, allowed: &[&str]) -> Result<(), String> {
    if value
        .as_object()
        .is_some_and(|object| object.keys().any(|key| !allowed.contains(&key.as_str())))
    {
        Err("unknown tool argument".into())
    } else {
        Ok(())
    }
}

fn required_string<'a>(value: &'a Value, name: &str) -> Result<&'a str, String> {
    value
        .get(name)
        .ok_or_else(|| format!("{name} is required"))?
        .as_str()
        .ok_or_else(|| format!("{name} must be a string"))
}

fn optional_string(value: &Value, name: &str) -> Result<Option<String>, String> {
    value
        .get(name)
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("{name} must be a string"))
        })
        .transpose()
}

fn required_version(value: &Value) -> Result<u64, String> {
    value
        .get("expected_version")
        .ok_or_else(|| "expected_version is required".to_owned())?
        .as_u64()
        .filter(|version| *version > 0)
        .ok_or_else(|| "expected_version must be a positive integer".into())
}

fn validate_title(title: &str) -> Result<(), String> {
    if title.trim().is_empty() {
        return Err("title is required".into());
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err("title must be at most 120 characters".into());
    }
    Ok(())
}

fn validate_note(note: &str) -> Result<(), String> {
    if note.chars().count() > MAX_NOTE_CHARS {
        Err("note must be at most 120 characters".into())
    } else {
        Ok(())
    }
}

fn validate_identifier(id: &str) -> Result<(), String> {
    if id.is_empty() {
        Err("id is required".into())
    } else {
        Ok(())
    }
}

fn validate_format(format: &str) -> Result<(), String> {
    if matches!(
        format,
        "document" | "slides" | "webpage" | "image" | "code" | "table"
    ) {
        Ok(())
    } else {
        Err("format must be document, slides, webpage, image, code, or table".into())
    }
}

fn validate_language(language: Option<&str>) -> Result<(), String> {
    if language.is_some_and(|language| language.chars().count() > MAX_LANGUAGE_CHARS) {
        Err("language must be at most 32 characters".into())
    } else {
        Ok(())
    }
}

/// The language of a code artifact. A model often sends one with a page or a document, so any
/// other format drops it instead of failing the call.
fn code_language(value: &Value) -> Result<Option<String>, String> {
    let language = optional_string(value, "language")?;
    Ok(language.filter(|_| value.get("format").and_then(Value::as_str) == Some("code")))
}

fn success_json(info: &ArtifactInfo) -> Result<String, String> {
    serde_json::to_string(&json!({
        "artifact_id": info.id,
        "title": info.title,
        "format": info.format,
        "version": info.version,
    }))
    .map_err(|_| "could not encode artifact result".to_owned())
}

fn output(text: String) -> ToolOutput {
    ToolOutput { text }
}

fn map_source_error(error: ArtifactToolError) -> Result<ToolOutput, String> {
    Err(match error {
        ArtifactToolError::Invalid(message) => message,
        ArtifactToolError::NotFound => {
            "No artifact has that id. Use the id from artifact_create.".to_owned()
        }
        ArtifactToolError::Conflict { current_version } => format!(
            "The person changed this artifact: it is now version {current_version}. Call artifact_read, keep their changes, then call artifact_update with expected_version {current_version}."
        ),
        ArtifactToolError::Unavailable => "The artifact library is unavailable.".to_owned(),
    })
}

#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod read_tests;
#[cfg(test)]
mod tests;
