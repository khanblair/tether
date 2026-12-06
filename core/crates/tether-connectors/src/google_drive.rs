#![allow(clippy::missing_errors_doc)]

use tokio_util::sync::CancellationToken;

use super::google_protocol::{
    JSON_CONTENT_TYPE, drive_list_url, drive_url, export_url, html_escape, parse_drive_file,
    parse_upload, parse_values, sheets_url, upload_metadata, upload_parts, upload_url, values_body,
};
use super::{
    DriveFile, DriveKind, DriveWriteResult, GoogleClient, GoogleError, GoogleResponse,
    REQUEST_TIMEOUT, Request, SheetsReadResult,
};

const MAX_WRITE_BYTES: usize = 5 * 1024 * 1024;
const MAX_READ_BYTES: u64 = 10 * 1024 * 1024;
const SHEET_CELL_LIMIT: usize = 5_000;

struct UploadSpec<'a> {
    id: Option<&'a str>,
    name: &'a str,
    kind: DriveKind,
    content: &'a str,
    method: &'a str,
}

impl GoogleClient {
    /// Lists files created by this connector.
    pub async fn drive_list(
        &self,
        name_filter: Option<&str>,
        limit: usize,
        cancel: &CancellationToken,
    ) -> Result<Vec<DriveFile>, GoogleError> {
        let request = Request {
            method: "GET".into(),
            url: drive_list_url(name_filter, limit),
            bearer: None,
            headers: Vec::new(),
            body: None,
            content_type: None,
            timeout: REQUEST_TIMEOUT,
        };
        let response = self.authorized(request, cancel).await?;
        let value = self.json_success(response, "Google Drive list response is invalid")?;
        value["files"]
            .as_array()
            .ok_or_else(|| GoogleError::Protocol("Google Drive list response has no files".into()))?
            .iter()
            .map(parse_drive_file)
            .collect()
    }

    /// Reads metadata for one file.
    pub async fn drive_get(
        &self,
        id: &str,
        cancel: &CancellationToken,
    ) -> Result<DriveFile, GoogleError> {
        let request = Request {
            method: "GET".into(),
            url: drive_url(id)?,
            bearer: None,
            headers: Vec::new(),
            body: None,
            content_type: None,
            timeout: REQUEST_TIMEOUT,
        };
        let response = self.authorized(request, cancel).await?;
        parse_drive_file(&self.json_success(response, "Google Drive response is invalid")?)
    }

    /// Reads a text, Doc, or Sheet file.
    pub async fn drive_read(
        &self,
        id: &str,
        cancel: &CancellationToken,
    ) -> Result<String, GoogleError> {
        let file = self.drive_get(id, cancel).await?;
        if file.size > MAX_READ_BYTES {
            return Err(GoogleError::TooLarge);
        }
        let url = read_url(id, &file.mime_type)?;
        let request = Request {
            method: "GET".into(),
            url,
            bearer: None,
            headers: Vec::new(),
            body: None,
            content_type: None,
            timeout: REQUEST_TIMEOUT,
        };
        let response = self.authorized(request, cancel).await?;
        String::from_utf8(response.body)
            .map_err(|_| GoogleError::Protocol("Google file content is not text".into()))
    }

    /// Creates a Doc, Sheet, or text file.
    pub async fn drive_create(
        &self,
        name: &str,
        kind: DriveKind,
        content: &str,
        cancel: &CancellationToken,
    ) -> Result<DriveWriteResult, GoogleError> {
        let method = "POST";
        self.drive_upload(
            UploadSpec {
                id: None,
                name,
                kind,
                content,
                method,
            },
            cancel,
        )
        .await
    }

    /// Replaces a file's content.
    pub async fn drive_update(
        &self,
        id: &str,
        content: &str,
        cancel: &CancellationToken,
    ) -> Result<DriveWriteResult, GoogleError> {
        if content.len() > MAX_WRITE_BYTES {
            return Err(GoogleError::TooLarge);
        }
        let file = self.drive_get(id, cancel).await?;
        let kind = drive_kind(&file.mime_type);
        self.drive_upload(
            UploadSpec {
                id: Some(id),
                name: &file.name,
                kind,
                content,
                method: "PATCH",
            },
            cancel,
        )
        .await
    }

    async fn drive_upload(
        &self,
        spec: UploadSpec<'_>,
        cancel: &CancellationToken,
    ) -> Result<DriveWriteResult, GoogleError> {
        if spec.content.len() > MAX_WRITE_BYTES {
            return Err(GoogleError::TooLarge);
        }
        let url = upload_url(spec.id)?;
        let request = upload_request(
            spec.method,
            url.clone(),
            spec.name,
            spec.kind,
            false,
            spec.content,
        );
        let response = self.authorized_raw(request, cancel).await?;
        let should_retry_html = spec.kind == DriveKind::Doc
            && (400..500).contains(&response.status)
            && !matches!(
                super::google_auth::status_error(&response),
                GoogleError::RateLimited { .. }
                    | GoogleError::NotFound
                    | GoogleError::InvalidCredentials
            );
        if should_retry_html {
            let fallback_content = format!(
                "<html><body><pre>{}</pre></body></html>",
                html_escape(spec.content)
            );
            let fallback = upload_request(
                spec.method,
                url,
                spec.name,
                spec.kind,
                true,
                &fallback_content,
            );
            let response = self.authorized_raw(fallback, cancel).await?;
            let response = self.success_response(response)?;
            return write_result(&response, true);
        }
        let response = self.success_response(response)?;
        write_result(&response, false)
    }

    /// Reads a bounded Sheet range.
    pub async fn sheets_read(
        &self,
        id: &str,
        range: &str,
        cancel: &CancellationToken,
    ) -> Result<SheetsReadResult, GoogleError> {
        let request = Request {
            method: "GET".into(),
            url: sheets_url(id, range)?,
            bearer: None,
            headers: Vec::new(),
            body: None,
            content_type: None,
            timeout: REQUEST_TIMEOUT,
        };
        let response = self.authorized(request, cancel).await?;
        let (rows, cut) = parse_values(&response.body, SHEET_CELL_LIMIT)?;
        Ok(SheetsReadResult { rows, cut })
    }

    /// Writes or appends rows to a Sheet range and stores values as text.
    #[allow(clippy::too_many_arguments)]
    pub async fn sheets_write(
        &self,
        id: &str,
        range: &str,
        rows: Vec<Vec<String>>,
        append: bool,
        cancel: &CancellationToken,
    ) -> Result<(), GoogleError> {
        let mut url = sheets_url(id, range)?;
        let method = if append {
            url.push_str(":append?valueInputOption=RAW&insertDataOption=INSERT_ROWS");
            "POST"
        } else {
            url.push_str("?valueInputOption=RAW");
            "PUT"
        };
        let request = Request {
            method: method.into(),
            url,
            bearer: None,
            headers: Vec::new(),
            body: Some(values_body(range, &rows)),
            content_type: Some(JSON_CONTENT_TYPE.into()),
            timeout: REQUEST_TIMEOUT,
        };
        if request
            .body
            .as_ref()
            .is_some_and(|body| body.len() > MAX_WRITE_BYTES)
        {
            return Err(GoogleError::TooLarge);
        }
        let response = self.authorized(request, cancel).await?;
        self.json_success(response, "Google Sheets write response is invalid")
            .map(|_| ())
    }
}

fn read_url(id: &str, mime_type: &str) -> Result<String, GoogleError> {
    if mime_type == "application/vnd.google-apps.document" {
        export_url(id, "text/markdown")
    } else if mime_type == "application/vnd.google-apps.spreadsheet" {
        export_url(id, "text/csv")
    } else if mime_type.starts_with("text/") {
        Ok(format!("{}?alt=media", drive_url(id)?))
    } else {
        Err(GoogleError::Protocol(
            "Google file type cannot be read as text".into(),
        ))
    }
}

fn drive_kind(mime_type: &str) -> DriveKind {
    if mime_type == "application/vnd.google-apps.document" {
        DriveKind::Doc
    } else if mime_type == "application/vnd.google-apps.spreadsheet" {
        DriveKind::Sheet
    } else {
        DriveKind::Text
    }
}

#[allow(clippy::too_many_arguments)]
fn upload_request(
    method: &str,
    url: String,
    name: &str,
    kind: DriveKind,
    html: bool,
    content: &str,
) -> Request {
    let (metadata, media_type) = upload_metadata(name, kind, html);
    let (body, content_type) = upload_parts(&metadata, media_type, content.as_bytes());
    Request {
        method: method.into(),
        url,
        bearer: None,
        headers: Vec::new(),
        body: Some(body),
        content_type: Some(content_type),
        timeout: REQUEST_TIMEOUT,
    }
}

fn write_result(
    response: &GoogleResponse,
    used_html_fallback: bool,
) -> Result<DriveWriteResult, GoogleError> {
    Ok(DriveWriteResult {
        id: parse_upload(&response.body)?,
        used_html_fallback,
    })
}
