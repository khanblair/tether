use crate::error::ArtifactError;

const BLOCKED_FUNCTIONS: [&str; 10] = [
    "WEBSERVICE",
    "HYPERLINK",
    "DDE",
    "CALL",
    "REGISTER",
    "REGISTER.ID",
    "EXEC",
    "RTD",
    "FILTERXML",
    "IMPORTDATA",
];

/// Quotes a CSV cell and protects values that Excel may treat as formulas.
pub(crate) fn csv_cell(value: &str) -> String {
    let value = if needs_csv_prefix(value) {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    format!("\"{}\"", value.replace('"', "\"\""))
}

/// Rejects formula features that can execute code or access external data.
pub(crate) fn check_formula(cell: &str, expression: &str) -> Result<(), ArtifactError> {
    let bytes = expression.as_bytes();
    let mut index = 0;
    let mut in_string = false;
    while index < bytes.len() {
        if in_string {
            index = string_index(bytes, index, &mut in_string);
            continue;
        }
        if bytes[index] == b'"' {
            in_string = true;
        } else if matches!(bytes[index], b'|' | b'[') {
            return Err(external_reference_error(cell));
        } else if let Some(function) = BLOCKED_FUNCTIONS
            .iter()
            .find(|name| function_at(expression, index, name))
        {
            return Err(ArtifactError::Invalid(format!(
                "formula in {cell} uses {function}, which an export cannot include"
            )));
        }
        index += 1;
    }
    Ok(())
}

pub(crate) fn needs_csv_prefix(value: &str) -> bool {
    if value.is_empty() || value.starts_with('\'') {
        return false;
    }
    if value.parse::<f64>().is_ok_and(f64::is_finite) {
        return false;
    }
    matches!(
        value.as_bytes().first(),
        Some(b'=' | b'+' | b'-' | b'@' | b'\t' | b'\r')
    )
}

fn string_index(bytes: &[u8], index: usize, in_string: &mut bool) -> usize {
    if bytes[index] == b'"' {
        if bytes.get(index + 1) == Some(&b'"') {
            return index + 2;
        }
        *in_string = false;
    }
    index + 1
}

fn function_at(expression: &str, index: usize, name: &str) -> bool {
    let name_start = if ascii_at(expression, index, "_xlfn.") {
        index + "_xlfn.".len()
    } else {
        index
    };
    if is_identifier_byte(expression.as_bytes().get(index.wrapping_sub(1)))
        || !ascii_at(expression, name_start, name)
    {
        return false;
    }
    let mut end = name_start + name.len();
    while expression
        .as_bytes()
        .get(end)
        .is_some_and(u8::is_ascii_whitespace)
    {
        end += 1;
    }
    expression.as_bytes().get(end) == Some(&b'(')
}

fn ascii_at(expression: &str, index: usize, text: &str) -> bool {
    expression
        .as_bytes()
        .get(index..index + text.len())
        .is_some_and(|part| part.eq_ignore_ascii_case(text.as_bytes()))
}

fn is_identifier_byte(byte: Option<&u8>) -> bool {
    byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.'))
}

fn external_reference_error(cell: &str) -> ArtifactError {
    ArtifactError::Invalid(format!("formula in {cell} uses an external reference"))
}
