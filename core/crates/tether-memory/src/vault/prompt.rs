//! Prompt fencing for untrusted vault notes.

use super::VaultNote;

impl VaultNote {
    /// Formats the note as fenced, untrusted prompt data.
    #[must_use]
    pub fn prompt_block(&self) -> String {
        let source = crate::safety::redact_untrusted(&self.source)
            .replace("</vault_note>", "&lt;/vault_note&gt;");
        format!(
            "<vault_note path=\"{}\">\n{source}\n</vault_note>",
            self.path.replace('\"', "&quot;")
        )
    }
}
