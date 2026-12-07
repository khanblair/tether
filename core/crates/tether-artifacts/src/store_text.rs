use super::{ArtifactStore, MAX_REVISIONS, now, revision_for};
use crate::error::ArtifactError;
use crate::model::{Artifact, ArtifactId, ArtifactKind, Metadata, TextVersion};
use crate::payload::{ArtifactPayload, TextPayload};

/// Maximum number of Text revisions retained after a save.
const MAX_TEXT_REVISIONS: usize = 50;
/// Maximum combined UTF-8 size of retained Text revision snapshots.
const MAX_TEXT_HISTORY_BYTES: usize = 2 * 1024 * 1024;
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
        if payload.kind() != kind {
            return Err(ArtifactError::Invalid(
                "The artifact kind does not match its payload.".into(),
            ));
        }
        payload.validate()?;
        if metadata.title.trim().is_empty() {
            return Err(ArtifactError::Invalid("The title is empty.".into()));
        }
        let _g = super::ARTIFACT_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = now();
        let mut artifact = Artifact {
            id: ArtifactId::new(),
            kind,
            metadata,
            payload,
            revision: 1,
            created_at: now,
            updated_at: now,
            history: Vec::new(),
        };
        artifact
            .history
            .push(revision_for(1, now, &artifact.payload, author, note));
        let mut db = self.read()?;
        db.artifacts.push(artifact.clone());
        self.write(&db.artifacts)?;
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
        self.save_with_revision(
            id,
            expected_revision,
            current.metadata,
            ArtifactPayload::Text(TextPayload {
                format: current_text.format,
                language: current_text.language,
                text,
            }),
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
        let _g = super::ARTIFACT_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut db = self.read()?;
        let artifact = db
            .artifacts
            .iter_mut()
            .find(|artifact| &artifact.id == id)
            .ok_or_else(|| ArtifactError::NotFound(id.to_string()))?;
        if artifact.revision != expected_revision {
            return Err(ArtifactError::Conflict {
                expected: expected_revision,
                current: artifact.revision,
            });
        }
        if artifact.kind != payload.kind() {
            return Err(ArtifactError::Invalid(
                "The artifact kind cannot change.".into(),
            ));
        }
        if let (ArtifactPayload::Text(old), ArtifactPayload::Text(new)) =
            (&artifact.payload, &payload)
            && old.format != new.format
        {
            return Err(ArtifactError::Invalid(
                "The text format cannot change.".into(),
            ));
        }
        artifact.metadata = metadata;
        artifact.payload = payload;
        artifact.revision += 1;
        artifact.updated_at = now();
        artifact.history.push(revision_for(
            artifact.revision,
            artifact.updated_at,
            &artifact.payload,
            author,
            note,
        ));
        retain_history(artifact);
        let output = artifact.clone();
        self.write(&db.artifacts)?;
        Ok(output)
    }

    /// Returns the Text revisions newest first with their body sizes.
    ///
    /// # Errors
    /// Returns an error for an unknown ID, another artifact kind, or invalid history.
    pub fn text_versions(&self, id: &ArtifactId) -> Result<Vec<TextVersion>, ArtifactError> {
        let artifact = self.get(id)?;
        if artifact.kind != ArtifactKind::Text {
            return Err(ArtifactError::Invalid(
                "The artifact is not a Text artifact.".into(),
            ));
        }
        artifact.history.iter().rev().map(text_version).collect()
    }

    /// Loads a Text payload from a retained revision snapshot.
    ///
    /// # Errors
    /// Returns an error when the artifact is not Text or the requested snapshot was pruned.
    pub fn text_at_revision(
        &self,
        id: &ArtifactId,
        number: u64,
    ) -> Result<TextPayload, ArtifactError> {
        let artifact = self.get(id)?;
        if artifact.kind != ArtifactKind::Text {
            return Err(ArtifactError::Invalid(
                "The artifact is not a Text artifact.".into(),
            ));
        }
        let revision = artifact
            .history
            .iter()
            .find(|revision| revision.number == number)
            .ok_or_else(|| {
                ArtifactError::Invalid("The text version is no longer available.".into())
            })?;
        let payload: ArtifactPayload = serde_json::from_str(&revision.snapshot)?;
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

fn text_version(revision: &crate::model::Revision) -> Result<TextVersion, ArtifactError> {
    let payload: ArtifactPayload = serde_json::from_str(&revision.snapshot)?;
    let ArtifactPayload::Text(payload) = payload else {
        return Err(ArtifactError::Invalid(
            "The text version has an invalid snapshot.".into(),
        ));
    };
    Ok(TextVersion {
        number: revision.number,
        author: revision.author.clone(),
        note: revision.note.clone(),
        saved_at: revision.updated_at,
        bytes: payload.text.len() as u64,
    })
}

fn retain_history(artifact: &mut Artifact) {
    let max_revisions = if artifact.kind == ArtifactKind::Text {
        MAX_TEXT_REVISIONS
    } else {
        MAX_REVISIONS
    };
    if artifact.history.len() > max_revisions {
        artifact
            .history
            .drain(..artifact.history.len() - max_revisions);
    }
    if artifact.kind == ArtifactKind::Text {
        while artifact.history.len() > MIN_TEXT_REVISIONS
            && snapshot_bytes(&artifact.history) > MAX_TEXT_HISTORY_BYTES
        {
            artifact.history.remove(0);
        }
    }
}

fn snapshot_bytes(history: &[crate::model::Revision]) -> usize {
    history.iter().map(|revision| revision.snapshot.len()).sum()
}
