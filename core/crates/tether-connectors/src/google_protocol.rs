#![allow(clippy::missing_errors_doc)]

use std::fmt::Write;

use serde_json::{Value, json};

use super::google_error::GoogleError;

pub(crate) const DEVICE_CODE_URL: &str = "https://oauth2.googleapis.com/device/code";
pub(crate) const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub(crate) const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
pub(crate) const USERINFO_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";
pub(crate) const DRIVE_FILES_URL: &str = "https://www.googleapis.com/drive/v3/files";
pub(crate) const DRIVE_UPLOAD_URL: &str = "https://www.googleapis.com/upload/drive/v3/files";
pub(crate) const SHEETS_VALUES_URL: &str = "https://sheets.googleapis.com/v4/spreadsheets";
pub(crate) const FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded";
pub(crate) const JSON_CONTENT_TYPE: &str = "application/json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DeviceCodeReply {
    pub device_code: String,
    pub user_code: String,
    pub verification_url: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TokenReply {
    pub access_token: String,
    pub expires_in: u64,
    pub refresh_token: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OAuthError {
    Pending,
    SlowDown,
    Denied,
    Expired,
    InvalidGrant,
    Other,
}

pub(crate) fn device_code_body(client_id: &str) -> Vec<u8> {
    form(&[
        ("client_id", client_id),
        (
            "scope",
            "https://www.googleapis.com/auth/drive.file openid email",
        ),
    ])
}

pub(crate) fn token_poll_body(client_id: &str, secret: &str, device_code: &str) -> Vec<u8> {
    form(&[
        ("client_id", client_id),
        ("client_secret", secret),
        ("device_code", device_code),
        ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
    ])
}

pub(crate) fn refresh_body(client_id: &str, secret: &str, refresh_token: &str) -> Vec<u8> {
    form(&[
        ("client_id", client_id),
        ("client_secret", secret),
        ("refresh_token", refresh_token),
        ("grant_type", "refresh_token"),
    ])
}

pub(crate) fn revoke_body(refresh_token: &str) -> Vec<u8> {
    form(&[("token", refresh_token)])
}

fn form(fields: &[(&str, &str)]) -> Vec<u8> {
    fields
        .iter()
        .map(|(name, value)| format!("{}={}", encode_form(name), encode_form(value)))
        .collect::<Vec<_>>()
        .join("&")
        .into_bytes()
}

fn encode_form(value: &str) -> String {
    encode_bytes(value.as_bytes(), true)
}

fn encode_path_segment(value: &str) -> String {
    encode_bytes(value.as_bytes(), false)
}

fn encode_bytes(bytes: &[u8], form_space: bool) -> String {
    let mut encoded = String::new();
    for byte in bytes {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'*') {
            encoded.push(*byte as char);
        } else if form_space && *byte == b' ' {
            encoded.push('+');
        } else {
            write!(encoded, "%{byte:02X}").ok();
        }
    }
    encoded
}

pub(crate) fn parse_device_code(body: &[u8]) -> Result<DeviceCodeReply, GoogleError> {
    let value = json_body(body, "Google device-code response is invalid")?;
    Ok(DeviceCodeReply {
        device_code: required_string(
            &value,
            "device_code",
            "Google device-code response is incomplete",
        )?,
        user_code: required_string(
            &value,
            "user_code",
            "Google device-code response is incomplete",
        )?,
        verification_url: value["verification_url"]
            .as_str()
            .or_else(|| value["verification_uri"].as_str())
            .map(str::to_owned)
            .ok_or_else(|| {
                GoogleError::Protocol("Google device-code response is incomplete".into())
            })?,
        expires_in: required_u64(
            &value,
            "expires_in",
            "Google device-code response is incomplete",
        )?,
        interval: required_u64(
            &value,
            "interval",
            "Google device-code response is incomplete",
        )?
        .max(5),
    })
}

pub(crate) fn parse_token(body: &[u8]) -> Result<TokenReply, OAuthError> {
    let value = serde_json::from_slice::<Value>(body).map_err(|_| OAuthError::Other)?;
    if value.get("error").is_some() {
        return Err(parse_oauth_error(&value));
    }
    let Some(access_token) = value["access_token"].as_str() else {
        return Err(OAuthError::Other);
    };
    let Some(expires_in) = value["expires_in"].as_u64() else {
        return Err(OAuthError::Other);
    };
    Ok(TokenReply {
        access_token: access_token.to_owned(),
        expires_in,
        refresh_token: value["refresh_token"].as_str().map(str::to_owned),
    })
}

pub(crate) fn parse_oauth_error(value: &Value) -> OAuthError {
    match value["error"].as_str() {
        Some("authorization_pending") => OAuthError::Pending,
        Some("slow_down") => OAuthError::SlowDown,
        Some("access_denied") => OAuthError::Denied,
        Some("expired_token") => OAuthError::Expired,
        Some("invalid_grant") => OAuthError::InvalidGrant,
        _ => OAuthError::Other,
    }
}

fn json_body(body: &[u8], message: &str) -> Result<Value, GoogleError> {
    serde_json::from_slice(body).map_err(|_| GoogleError::Protocol(message.into()))
}

fn required_string(value: &Value, key: &str, message: &str) -> Result<String, GoogleError> {
    value[key]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| GoogleError::Protocol(message.into()))
}

fn required_u64(value: &Value, key: &str, message: &str) -> Result<u64, GoogleError> {
    value[key]
        .as_u64()
        .ok_or_else(|| GoogleError::Protocol(message.into()))
}

/// Returns whether a string is a well-formed Drive file id.
#[must_use]
pub fn valid_file_id(id: &str) -> bool {
    (1..=100).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

/// Returns whether a string is a well-formed Sheets range.
#[must_use]
pub fn valid_range(range: &str) -> bool {
    (1..=100).contains(&range.len())
        && range.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(byte, b'_' | b'!' | b':' | b'$' | b'\'' | b'.' | b' ' | b'-')
        })
}

pub(crate) fn range_segment(range: &str) -> Result<String, GoogleError> {
    if !valid_range(range) {
        return Err(GoogleError::BadRange);
    }
    Ok(encode_path_segment(range))
}

pub(crate) fn drive_list_url(filter: Option<&str>, limit: usize) -> String {
    let mut query = format!(
        "q=trashed%20%3D%20false&pageSize={}&fields=files(id,name,mimeType,size,modifiedTime)",
        limit.min(50)
    );
    if let Some(filter) = filter {
        let escaped = filter.replace('\\', "\\\\").replace('\'', "\\'");
        query.push_str("%20and%20name%20contains%20%27");
        query.push_str(&encode_path_segment(&escaped));
        query.push_str("%27");
    }
    format!("{DRIVE_FILES_URL}?{query}")
}

pub(crate) fn drive_url(id: &str) -> Result<String, GoogleError> {
    if !valid_file_id(id) {
        return Err(GoogleError::BadId);
    }
    Ok(format!("{DRIVE_FILES_URL}/{}", encode_path_segment(id)))
}

pub(crate) fn export_url(id: &str, mime_type: &str) -> Result<String, GoogleError> {
    Ok(format!(
        "{}/export?mimeType={}",
        drive_url(id)?,
        encode_path_segment(mime_type)
    ))
}

pub(crate) fn sheets_url(id: &str, range: &str) -> Result<String, GoogleError> {
    Ok(format!(
        "{}/{}/values/{}",
        SHEETS_VALUES_URL,
        encode_path_segment(valid_id(id)?),
        range_segment(range)?
    ))
}

fn valid_id(id: &str) -> Result<&str, GoogleError> {
    if valid_file_id(id) {
        Ok(id)
    } else {
        Err(GoogleError::BadId)
    }
}

pub(crate) fn upload_url(id: Option<&str>) -> Result<String, GoogleError> {
    match id {
        Some(id) => Ok(format!(
            "{DRIVE_UPLOAD_URL}/{}?uploadType=multipart",
            encode_path_segment(valid_id(id)?)
        )),
        None => Ok(format!("{DRIVE_UPLOAD_URL}?uploadType=multipart")),
    }
}

pub(crate) fn upload_metadata(
    name: &str,
    kind: super::DriveKind,
    html: bool,
) -> (String, &'static str) {
    match kind {
        super::DriveKind::Doc => (
            json!({"name": name, "mimeType": "application/vnd.google-apps.document"}).to_string(),
            if html { "text/html" } else { "text/markdown" },
        ),
        super::DriveKind::Sheet => (
            json!({"name": name, "mimeType": "application/vnd.google-apps.spreadsheet"})
                .to_string(),
            "text/csv",
        ),
        super::DriveKind::Text => (
            json!({"name": name, "mimeType": "text/plain"}).to_string(),
            "text/plain",
        ),
    }
}

pub(crate) fn upload_parts(metadata: &str, media_type: &str, content: &[u8]) -> (Vec<u8>, String) {
    let boundary = upload_boundary(metadata, content);
    let body = format!(
        "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n--{boundary}\r\nContent-Type: {media_type}\r\n\r\n{}\r\n--{boundary}--\r\n",
        String::from_utf8_lossy(content)
    )
    .into_bytes();
    let content_type = format!("multipart/related; boundary={boundary}");
    (body, content_type)
}

fn upload_boundary(metadata: &str, content: &[u8]) -> String {
    let mut counter = 0;
    loop {
        let boundary = format!("tether-google-boundary-{counter}");
        if !contains_bytes(metadata.as_bytes(), boundary.as_bytes())
            && !contains_bytes(content, boundary.as_bytes())
        {
            return boundary;
        }
        counter += 1;
    }
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

pub(crate) fn html_escape(content: &str) -> String {
    content
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub(crate) fn parse_drive_file(value: &Value) -> Result<super::DriveFile, GoogleError> {
    Ok(super::DriveFile {
        id: required_string(value, "id", "Google Drive response has no file id")?,
        name: required_string(value, "name", "Google Drive response has no file name")?,
        mime_type: required_string(value, "mimeType", "Google Drive response has no file type")?,
        size: value["size"].as_u64().unwrap_or(0),
        modified_time: value["modifiedTime"].as_str().map(str::to_owned),
    })
}

pub(crate) fn parse_upload(body: &[u8]) -> Result<String, GoogleError> {
    let value = json_body(body, "Google Drive upload response is invalid")?;
    required_string(&value, "id", "Google Drive upload response has no file id")
}

pub(crate) fn parse_values(
    body: &[u8],
    limit: usize,
) -> Result<(Vec<Vec<String>>, bool), GoogleError> {
    let value = json_body(body, "Google Sheets response is invalid")?;
    let rows = match value.get("values") {
        None => return Ok((Vec::new(), false)),
        Some(rows) => rows
            .as_array()
            .ok_or_else(|| GoogleError::Protocol("Google Sheets response has no values".into()))?,
    };
    let mut count = 0;
    let mut cut = false;
    let mut output = Vec::new();
    for row in rows {
        let cells = row
            .as_array()
            .ok_or_else(|| GoogleError::Protocol("Google Sheets row is invalid".into()))?;
        let (output_row, row_cut) = parse_row(cells, &mut count, limit);
        cut |= row_cut;
        if !output_row.is_empty() || !row_cut {
            output.push(output_row);
        }
        if cut {
            break;
        }
    }
    Ok((output, cut))
}

fn parse_row(cells: &[Value], count: &mut usize, limit: usize) -> (Vec<String>, bool) {
    let mut output = Vec::new();
    for cell in cells {
        if *count >= limit {
            return (output, true);
        }
        output.push(
            cell.as_str()
                .map_or_else(|| cell.to_string(), str::to_owned),
        );
        *count += 1;
    }
    (output, false)
}

pub(crate) fn values_body(range: &str, rows: &[Vec<String>]) -> Vec<u8> {
    json!({"range": range, "majorDimension": "ROWS", "values": rows})
        .to_string()
        .into_bytes()
}
