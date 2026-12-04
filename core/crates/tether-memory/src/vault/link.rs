//! Link kinds in the Obsidian-compatible vault.

/// The kind of a parsed vault link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultLinkKind {
    /// A normal Obsidian wikilink.
    Wikilink,
    /// An Obsidian embedded note or file.
    Embed,
}

impl VaultLinkKind {
    /// Returns the database value for this link kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wikilink => "wikilink",
            Self::Embed => "embed",
        }
    }
}
