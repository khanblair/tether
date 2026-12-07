use super::layout::{self, ArtifactMeta, RevisionIndex};
use super::{ArtifactStore, MAX_REVISIONS, now, revision_for};
use crate::error::ArtifactError;
use crate::model::{Artifact, ArtifactId, ArtifactKind, Metadata, TextVersion};
use crate::payload::{ArtifactPayload, TextPayload};

/// Maximum number of Text revisions retained after a save.
const MAX_TEXT_REVISIONS: usize = 50;
/// Maximum combined UTF-8 size of retained Text revision bodies.
const MAX_TEXT_HISTORY_BYTES: u64 = 16 * 1024 * 1024;
/// Minimum number of newest Text revisions retained after pruning.
const MIN_TEXT_REVISIONS: usize = 2;

impl ArtifactStore {
    /// Creates a Text artifact with its first revision attribution.
    ///
    /// # Errors
    /// Returns an error for invalid text, title, or storage failure.
    #[expect(
        clippy::too_many_arguments,
        reason = "the public Text creation API carries its required metadata"
    )]
    pub fn create_text(
        &self,
        title: impl Into<String>,
        payload: TextPayload,
        source_project_id: Option<String>,
        source_session_id: Option<String>,
        author: &str,
        note: Option<&str>,
    ) -> Result<Artifact, ArtifactError> {
        self.create_with_revision(
            ArtifactKind::Text,
            Metadata {
                title: title.into(),
                source_project_id,
                source_session_id,
                ..Metadata::default()
            },
            ArtifactPayload::Text(payload),
            author.to_owned(),
            note.map(str::to_owned),
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the internal creation helper carries the revision attribution"
    )]
    pub(super) fn create_with_revision(
        &self,
        kind: ArtifactKind,
        metadata: Metadata,
        payload: ArtifactPayload,
        author: String,
        note: Option<String>,
    ) -> Result<Artifact, ArtifactError> {
        validate_new_artifact(kind, &metadata, &payload)?;
        let _guard = super::lock_artifacts();
        let now = now();
        let revision = revision_for(1, now, &payload, author, note)?;
        let mut artifact = Artifact {
            id: ArtifactId::new(),
            kind,
            metadata,
            payload,
            revision: 1,
            created_at: now,
            updated_at: now,
            history: vec![revision.clone()],
        };
        let history = vec![RevisionIndex::from_revision(&revision, &artifact.payload)];
        let snapshot = serde_json::to_string(&artifact.payload)?;
        artifact.history[0].snapshot = snapshot;
        layout::write_new_artifact(self, &artifact, &history)?;
        artifact.history[0].snapshot.clear();
        Ok(artifact)
    }

    /// Saves the next Text revision while preserving its format and language.
    ///
    /// # Errors
    /// Returns an error for invalid text, a revision conflict, a kind mismatch, or storage
    /// failure.
    #[expect(
        clippy::too_many_arguments,
        reason = "the public Text save API carries its required revision metadata"
    )]
    pub fn save_text(
        &self,
        id: &ArtifactId,
        expected_revision: u64,
        text: String,
        author: &str,
        note: Option<&str>,
    ) -> Result<Artifact, ArtifactError> {
        let current = self.get(id)?;
        let ArtifactPayload::Text(current_text) = current.payload else {
            return Err(ArtifactError::Invalid(
                "The artifact is not a Text artifact.".into(),
            ));
        };
        let payload = ArtifactPayload::Text(TextPayload {
            format: current_text.format,
            language: current_text.language,
            text,
        });
        self.save_with_revision(
            id,
            expected_revision,
            current.metadata,
            payload,
            author.to_owned(),
            note.map(str::to_owned),
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the internal save helper carries the revision attribution"
    )]
    pub(super) fn save_with_revision(
        &self,
        id: &ArtifactId,
        expected_revision: u64,
        metadata: Metadata,
        payload: ArtifactPayload,
        author: String,
        note: Option<String>,
    ) -> Result<Artifact, ArtifactError> {
        payload.validate()?;
        if metadata.title.trim().is_empty() {
            return Err(ArtifactError::Invalid("The title is empty.".into()));
        }
        let _guard = super::lock_artifacts();
        let old_meta = layout::read_meta(self, id)?;
        check_save_revision(&old_meta, expected_revision, &payload)?;
        let updated_at = now();
        let revision = revision_for(old_meta.revision + 1, updated_at, &payload, author, note)?;
        let new_index = RevisionIndex::from_revision(&revision, &payload);
        let mut history = old_meta.history.clone();
        history.push(new_index);
        let dropped = retain_history(&mut history, old_meta.kind);
        let snapshot = serde_json::to_string(&payload)?;
        let artifact = Artifact {
            id: old_meta.id.clone(),
            kind: old_meta.kind,
            metadata,
            payload,
            revision: revision.number,
            created_at: old_meta.created_at,
            updated_at,
            history: history.iter().map(RevisionIndex::revision).collect(),
        };
        layout::write_revision(self, id, revision.number, &snapshot)?;
        let meta = ArtifactMeta::from_artifact(&artifact, history.clone());
        layout::write_meta(self, id, &meta)?;
        if let Err(error) = layout::write_payload(self, id, &artifact.payload) {
            drop(layout::write_meta(self, id, &old_meta));
            return Err(error);
        }
        if !dropped.is_empty() {
            layout::remove_revision_files(self, id, &history);
        }
        Ok(artifact)
    }

    /// Returns the Text revisions newest first with their body sizes from the history index.
    ///
    /// # Errors
    /// Returns an error for an unknown ID, another artifact kind, or invalid history.
    pub fn text_versions(&self, id: &ArtifactId) -> Result<Vec<TextVersion>, ArtifactError> {
        let _guard = super::lock_artifacts();
        let meta = layout::read_meta(self, id)?;
        if meta.kind != ArtifactKind::Text {
            return Err(ArtifactError::Invalid(
                "The artifact is not a Text artifact.".into(),
            ));
        }
        Ok(meta
            .history
            .iter()
            .rev()
            .map(|revision| TextVersion {
                number: revision.number,
                author: revision.author.clone(),
                note: revision.note.clone(),
                saved_at: revision.updated_at,
                bytes: revision.bytes.unwrap_or(0),
            })
            .collect())
    }

    /// Loads one Text payload from one retained revision snapshot file.
    ///
    /// # Errors
    /// Returns an error when the artifact is not Text or the requested snapshot was pruned.
    pub fn text_at_revision(
        &self,
        id: &ArtifactId,
        number: u64,
    ) -> Result<TextPayload, ArtifactError> {
        let _guard = super::lock_artifacts();
        let meta = layout::read_meta(self, id)?;
        if meta.kind != ArtifactKind::Text {
            return Err(ArtifactError::Invalid(
                "The artifact is not a Text artifact.".into(),
            ));
        }
        if !meta
            .history
            .iter()
            .any(|revision| revision.number == number)
        {
            return Err(ArtifactError::Invalid(
                "The text version is no longer available.".into(),
            ));
        }
        let payload: ArtifactPayload = serde_json::from_slice(&std::fs::read(
            layout::revision_path(&layout::item_path(self, id), number),
        )?)?;
        let ArtifactPayload::Text(payload) = payload else {
            return Err(ArtifactError::Invalid(
                "The text version has an invalid snapshot.".into(),
            ));
        };
        Ok(payload)
    }

    /// Restores a retained Text snapshot as a new revision.
    ///
    /// # Errors
    /// Returns an error when the expected revision is stale, the snapshot was pruned, or storage
    /// fails.
    pub fn restore_text(
        &self,
        id: &ArtifactId,
        number: u64,
        expected_revision: u64,
    ) -> Result<Artifact, ArtifactError> {
        let payload = self.text_at_revision(id, number)?;
        let note = format!("Restored version {number}");
        self.save_text(id, expected_revision, payload.text, "restore", Some(&note))
    }
}

fn validate_new_artifact(
    kind: ArtifactKind,
    metadata: &Metadata,
    payload: &ArtifactPayload,
) -> Result<(), ArtifactError> {
    if payload.kind() != kind {
        return Err(ArtifactError::Invalid(
            "The artifact kind does not match its payload.".into(),
        ));
    }
    payload.validate()?;
    if metadata.title.trim().is_empty() {
        return Err(ArtifactError::Invalid("The title is empty.".into()));
    }
    Ok(())
}

fn check_save_revision(
    meta: &ArtifactMeta,
    expected_revision: u64,
    payload: &ArtifactPayload,
) -> Result<(), ArtifactError> {
    if meta.revision != expected_revision {
        return Err(ArtifactError::Conflict {
            expected: expected_revision,
            current: meta.revision,
        });
    }
    if meta.kind != payload.kind() {
        return Err(ArtifactError::Invalid(
            "The artifact kind cannot change.".into(),
        ));
    }
    if let (Some(format), ArtifactPayload::Text(payload)) = (meta.format, payload)
        && format != payload.format
    {
        return Err(ArtifactError::Invalid(
            "The text format cannot change.".into(),
        ));
    }
    Ok(())
}

fn retain_history(history: &mut Vec<RevisionIndex>, kind: ArtifactKind) -> Vec<RevisionIndex> {
    let maximum = if kind == ArtifactKind::Text {
        MAX_TEXT_REVISIONS
    } else {
        MAX_REVISIONS
    };
    let mut dropped = Vec::new();
    while history.len() > maximum {
        dropped.push(history.remove(0));
    }
    if kind == ArtifactKind::Text {
        while history.len() > MIN_TEXT_REVISIONS && history_bytes(history) > MAX_TEXT_HISTORY_BYTES
        {
            dropped.push(history.remove(0));
        }
    }
    dropped
}

fn history_bytes(history: &[RevisionIndex]) -> u64 {
    history
        .iter()
        .map(|revision| revision.bytes.unwrap_or(0))
        .sum()
}
