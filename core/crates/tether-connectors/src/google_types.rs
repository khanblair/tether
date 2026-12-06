//! Public value types of the Google Workspace client.

/// The kind of Drive file created by the connector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum DriveKind {
    Doc,
    Sheet,
    Text,
}

/// Drive file metadata returned by the connector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveFile {
    /// Drive file id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// MIME type.
    pub mime_type: String,
    /// Reported byte size.
    pub size: u64,
    /// RFC 3339 modified time, when supplied by Drive.
    pub modified_time: Option<String>,
}

/// The result of creating or updating a Drive file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveWriteResult {
    /// Created or updated file id.
    pub id: String,
    /// Whether a Doc used the HTML upload fallback.
    pub used_html_fallback: bool,
}

/// Sheet rows and whether the 5,000-cell limit cut the response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetsReadResult {
    /// Rows returned by Sheets.
    pub rows: Vec<Vec<String>>,
    /// Whether cells beyond the 5,000-cell limit were removed.
    pub cut: bool,
}
