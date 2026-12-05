use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use tether_quality::Thresholds;
use tether_store::{Store, project_dir};
use tether_types::ProjectId;

use super::{QualityRuntime, QualityRuntimeError};

const NUMERIC_KEYS: &[&str] = &[
    "function_lines",
    "kotlin_composable_lines",
    "nesting",
    "parameters",
    "file_lines",
    "test_file_lines",
    "duplicate_lines",
    "struct_fields",
    "struct_functions",
    "max_findings",
];

pub(super) fn set_project_threshold(
    runtime: &QualityRuntime,
    project_id: &str,
    key: &str,
    value: Option<u32>,
) -> Result<(), QualityRuntimeError> {
    validate_value(key, value)?;
    let store = Store::open(Path::new(&runtime.database_path))
        .map_err(|_| QualityRuntimeError::Unavailable)?;
    let project = store
        .load_project(&ProjectId::new(project_id))
        .map_err(|_| QualityRuntimeError::Unavailable)?
        .ok_or(QualityRuntimeError::NotFound)?;
    let root = project_dir(Path::new(&runtime.workspaces_root), &project);
    let path = root.join(".tether/config.toml");
    reject_symlink(path.parent().ok_or(QualityRuntimeError::Unavailable)?)?;
    reject_symlink(&path)?;
    let original = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return Err(QualityRuntimeError::Unavailable),
    };
    let updated = edit_config(&original, key, value)?;
    validate_config(&updated, key, value)?;
    write_config(&path, &updated)
}

fn reject_symlink(path: &Path) -> Result<(), QualityRuntimeError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(QualityRuntimeError::Unavailable),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(QualityRuntimeError::Unavailable),
    }
}

fn validate_value(key: &str, value: Option<u32>) -> Result<(), QualityRuntimeError> {
    if !NUMERIC_KEYS.contains(&key) {
        return Err(invalid_value("key is not a numeric quality threshold"));
    }
    if let Some(value) = value
        && !(1..=10_000).contains(&value)
    {
        return Err(invalid_value("value must be in the range 1..=10000"));
    }
    Ok(())
}

fn edit_config(
    original: &str,
    key: &str,
    value: Option<u32>,
) -> Result<String, QualityRuntimeError> {
    let newline = if original.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines = split_lines(original);
    let quality = find_quality_table(&lines)?;
    let Some((start, end)) = quality else {
        if value.is_none() {
            return Ok(original.to_owned());
        }
        return append_quality_table(original, key, value, newline);
    };
    let entry = find_key_line(&lines, start + 1, end, key)?;
    match (entry, value) {
        (Some(index), Some(value)) => {
            let ending = line_ending(&lines[index]);
            let comment = trailing_comment(&lines[index]);
            lines[index] = format!("{key} = {value}{comment}{ending}");
        }
        (Some(index), None) => {
            lines.remove(index);
        }
        (None, Some(value)) => {
            insert_quality_key(&mut lines, end, key, value, newline);
        }
        (None, None) => return Ok(original.to_owned()),
    }
    Ok(lines.concat())
}

fn find_quality_table(lines: &[String]) -> Result<Option<(usize, usize)>, QualityRuntimeError> {
    let mut quality_start = None;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = trim_line(line);
        if unsupported_header(trimmed) || unsupported_assignment(trimmed) {
            return Err(QualityRuntimeError::Unavailable);
        }
        if update_quality_header(&mut quality_start, trimmed, index)? {
            continue;
        }
        if let Some(start) = quality_start.filter(|_| is_table_header(trimmed)) {
            return Ok(Some((start, index)));
        }
    }
    Ok(quality_start.map(|start| (start, lines.len())))
}

fn update_quality_header(
    quality_start: &mut Option<usize>,
    line: &str,
    index: usize,
) -> Result<bool, QualityRuntimeError> {
    if line != "[quality]" {
        return Ok(false);
    }
    if quality_start.replace(index).is_some() {
        return Err(QualityRuntimeError::Unavailable);
    }
    Ok(true)
}

fn find_key_line(
    lines: &[String],
    start: usize,
    end: usize,
    key: &str,
) -> Result<Option<usize>, QualityRuntimeError> {
    for (index, line) in lines.iter().enumerate().take(end).skip(start) {
        let trimmed = trim_line(line);
        let Some((left, _)) = trimmed.split_once('=') else {
            continue;
        };
        let left = left.trim();
        if left.contains('.') {
            return Err(QualityRuntimeError::Unavailable);
        }
        if left == key {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

fn insert_quality_key(lines: &mut Vec<String>, index: usize, key: &str, value: u32, newline: &str) {
    if index > 0 && !lines[index - 1].ends_with('\n') {
        lines[index - 1].push_str(newline);
    }
    let has_following_line = index < lines.len();
    let ending = if has_following_line || lines.iter().any(|line| line.ends_with('\n')) {
        newline
    } else {
        ""
    };
    lines.insert(index, format!("{key} = {value}{ending}"));
}

fn append_quality_table(
    original: &str,
    key: &str,
    value: Option<u32>,
    newline: &str,
) -> Result<String, QualityRuntimeError> {
    let value = value.ok_or_else(|| invalid_value("a missing threshold cannot be removed"))?;
    let mut output = original.to_owned();
    if !output.is_empty() && !output.ends_with('\n') {
        output.push_str(newline);
    }
    output.push_str("[quality]");
    output.push_str(newline);
    write!(output, "{key} = {value}").map_err(|_| QualityRuntimeError::Unavailable)?;
    output.push_str(newline);
    Ok(output)
}

fn validate_config(text: &str, key: &str, value: Option<u32>) -> Result<(), QualityRuntimeError> {
    let table =
        toml::from_str::<toml::Table>(text).map_err(|_| QualityRuntimeError::Unavailable)?;
    let Some(quality) = table.get("quality").and_then(toml::Value::as_table) else {
        return value
            .is_none()
            .then_some(())
            .ok_or(QualityRuntimeError::Unavailable);
    };
    let (_, issues) = Thresholds::from_table(quality);
    if issues.iter().any(|issue| issue.key == key) {
        return Err(invalid_value("the written value is not accepted"));
    }
    Ok(())
}

fn write_config(path: &Path, text: &str) -> Result<(), QualityRuntimeError> {
    let parent = path.parent().ok_or(QualityRuntimeError::Unavailable)?;
    fs::create_dir_all(parent).map_err(|_| QualityRuntimeError::Unavailable)?;
    reject_symlink(parent)?;
    reject_symlink(path)?;
    let mode = file_mode(path);
    let temp_path = parent.join(format!(".config.toml.{}.tmp", std::process::id()));
    let mut temp = TempConfig::new(temp_path)?;
    let mut file = OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(temp.path())
        .map_err(|_| QualityRuntimeError::Unavailable)?;
    file.write_all(text.as_bytes())
        .map_err(|_| QualityRuntimeError::Unavailable)?;
    file.sync_all()
        .map_err(|_| QualityRuntimeError::Unavailable)?;
    set_file_mode(&file, mode)?;
    drop(file);
    fs::rename(temp.path(), path).map_err(|_| QualityRuntimeError::Unavailable)?;
    temp.keep();
    Ok(())
}

struct TempConfig {
    path: PathBuf,
}

impl TempConfig {
    fn new(path: PathBuf) -> Result<Self, QualityRuntimeError> {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|_| QualityRuntimeError::Unavailable)?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn keep(&mut self) {
        self.path = PathBuf::new();
    }
}

impl Drop for TempConfig {
    fn drop(&mut self) {
        if !self.path.as_os_str().is_empty() {
            drop(fs::remove_file(&self.path));
        }
    }
}

fn trim_line(line: &str) -> &str {
    line.trim_end_matches(['\r', '\n']).trim()
}

fn line_ending(line: &str) -> &str {
    if line.ends_with("\r\n") {
        "\r\n"
    } else if line.ends_with('\n') {
        "\n"
    } else {
        ""
    }
}

fn trailing_comment(line: &str) -> String {
    let content = trim_line(line);
    content.find('#').map_or_else(String::new, |index| {
        format!(" {}", content[index..].trim_start())
    })
}

fn split_lines(text: &str) -> Vec<String> {
    if text.is_empty() {
        Vec::new()
    } else {
        text.split_inclusive('\n').map(str::to_owned).collect()
    }
}

fn is_table_header(line: &str) -> bool {
    line.starts_with('[') && line.ends_with(']')
}

fn unsupported_header(line: &str) -> bool {
    line.starts_with("[quality.") || line.starts_with("[[quality")
}

fn unsupported_assignment(line: &str) -> bool {
    let Some((left, _)) = line.split_once('=') else {
        return false;
    };
    let left = left.trim();
    left == "quality" || left.starts_with("quality.")
}

fn invalid_value(message: &str) -> QualityRuntimeError {
    QualityRuntimeError::InvalidValue {
        message: message.to_owned(),
    }
}

#[cfg(unix)]
fn file_mode(path: &Path) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;

    fs::metadata(path)
        .ok()
        .map(|metadata| metadata.permissions().mode())
}

#[cfg(not(unix))]
fn file_mode(_path: &Path) -> Option<u32> {
    None
}

#[cfg(unix)]
fn set_file_mode(file: &std::fs::File, mode: Option<u32>) -> Result<(), QualityRuntimeError> {
    use std::os::unix::fs::PermissionsExt;

    if let Some(mode) = mode {
        file.set_permissions(std::fs::Permissions::from_mode(mode))
            .map_err(|_| QualityRuntimeError::Unavailable)?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn set_file_mode(_file: &std::fs::File, _mode: Option<u32>) -> Result<(), QualityRuntimeError> {
    Ok(())
}
