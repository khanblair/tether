use crate::error::ArtifactError;
use crate::payload::DataPayload;

/// Runs a bounded, read-only filter over a saved local dataset.
///
/// # Errors
/// Returns an error for an invalid query or unknown column.
#[expect(
    clippy::too_many_lines,
    reason = "the bounded filter parser and matcher share one validation path"
)]
#[expect(
    clippy::excessive_nesting,
    reason = "filter predicates are checked within the bounded row scan"
)]
#[expect(
    clippy::float_cmp,
    reason = "numeric query equality intentionally compares parsed values exactly"
)]
pub fn filter_data(
    data: &DataPayload,
    query: &str,
    limit: usize,
) -> Result<DataPayload, ArtifactError> {
    if query.len() > 256 || limit > 10_000 || data.rows.len() > 100_000 {
        return Err(ArtifactError::Invalid(
            "query or result limit exceeds bounds".into(),
        ));
    }
    let query = query.trim();
    let predicate = [">=", "<=", "!=", "=", ">", "<", "~"]
        .iter()
        .filter_map(|operator| query.find(operator).map(|position| (*operator, position)))
        .min_by_key(|(_, position)| *position)
        .map(|(operator, position)| {
            let column = query[..position].trim();
            let value = query[position + operator.len()..].trim();
            let index = data
                .columns
                .iter()
                .position(|name| name.eq_ignore_ascii_case(column))
                .ok_or_else(|| ArtifactError::Invalid("unknown query column".into()))?;
            if value.is_empty() {
                return Err(ArtifactError::Invalid("query value is empty".into()));
            }
            Ok((index, operator, value))
        })
        .transpose()?;
    let search = query.to_lowercase();
    let rows =
        data.rows
            .iter()
            .filter(|row| {
                if let Some((index, operator, expected)) = predicate {
                    let Some(actual) = row.get(index) else {
                        return false;
                    };
                    let text = actual
                        .as_str()
                        .map_or_else(|| actual.to_string(), str::to_owned);
                    let numeric = text.parse::<f64>().ok().zip(expected.parse::<f64>().ok());
                    match operator {
                        "=" => numeric
                            .map_or_else(|| text.eq_ignore_ascii_case(expected), |(a, b)| a == b),
                        "!=" => numeric
                            .map_or_else(|| !text.eq_ignore_ascii_case(expected), |(a, b)| a != b),
                        ">=" => numeric.is_some_and(|(a, b)| a >= b),
                        "<=" => numeric.is_some_and(|(a, b)| a <= b),
                        ">" => numeric.is_some_and(|(a, b)| a > b),
                        "<" => numeric.is_some_and(|(a, b)| a < b),
                        "~" => text.to_lowercase().contains(&expected.to_lowercase()),
                        _ => false,
                    }
                } else {
                    row.iter()
                        .any(|value| value.to_string().to_lowercase().contains(&search))
                }
            })
            .take(limit)
            .cloned()
            .collect();
    Ok(DataPayload {
        columns: data.columns.clone(),
        rows,
        chart: data.chart.clone(),
        query: query.to_owned(),
        view: data.view.clone(),
        table: data.table.clone(),
    })
}

#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;
