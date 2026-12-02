use std::collections::HashMap;

use crate::{ArtifactError, Formula, Sheet};

pub(crate) fn evaluate_sheet(sheet: &Sheet) -> Result<Vec<Vec<String>>, ArtifactError> {
    if sheet.rows.len() > 10_000
        || sheet.rows.iter().any(|row| row.len() > 256)
        || sheet.formulas.len() > 10_000
    {
        return Err(invalid("sheet exceeds formula bounds"));
    }
    let mut formulas = HashMap::new();
    for Formula { cell, expression } in &sheet.formulas {
        let normalized = cell.to_ascii_uppercase();
        parse_cell(&normalized).ok_or_else(|| invalid("invalid formula cell"))?;
        if formulas.insert(normalized, expression.as_str()).is_some() {
            return Err(invalid("duplicate formula cell"));
        }
    }
    let mut output = sheet.rows.clone();
    for cell in formulas.keys() {
        let (col, row) = parse_cell(cell).ok_or_else(|| invalid("invalid formula cell"))?;
        let value = evaluate_cell(cell, sheet, &formulas, &mut Vec::new())?;
        if row >= output.len() {
            output.resize(row + 1, Vec::new());
        }
        if col >= output[row].len() {
            output[row].resize(col + 1, String::new());
        }
        output[row][col] = value.to_string();
    }
    Ok(output)
}

fn invalid(message: &str) -> ArtifactError {
    ArtifactError::Invalid(message.into())
}

fn parse_cell(name: &str) -> Option<(usize, usize)> {
    let split = name.find(|ch: char| ch.is_ascii_digit())?;
    if split == 0
        || split > 3
        || !name[..split].bytes().all(|ch| ch.is_ascii_uppercase())
        || !name[split..].bytes().all(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    let col = name[..split]
        .bytes()
        .try_fold(0usize, |value, ch| {
            value.checked_mul(26)?.checked_add((ch - b'A' + 1) as usize)
        })?
        .checked_sub(1)?;
    let row = name[split..].parse::<usize>().ok()?.checked_sub(1)?;
    (col < 256 && row < 10_000).then_some((col, row))
}

fn evaluate_cell<'a>(
    name: &str,
    sheet: &'a Sheet,
    formulas: &HashMap<String, &'a str>,
    stack: &mut Vec<String>,
) -> Result<f64, ArtifactError> {
    let name = name.to_ascii_uppercase();
    if stack.iter().any(|item| item == &name) {
        return Err(invalid("formula cycle detected"));
    }
    let (col, row) = parse_cell(&name).ok_or_else(|| invalid("invalid cell reference"))?;
    if let Some(expression) = formulas.get(&name) {
        stack.push(name);
        let mut parser = Parser {
            input: expression.trim().trim_start_matches('=').as_bytes(),
            offset: 0,
            sheet,
            formulas,
            stack,
        };
        let value = parser.expression()?;
        parser.skip_space();
        if parser.offset != parser.input.len() {
            return Err(invalid("invalid formula syntax"));
        }
        parser.stack.pop();
        if !value.is_finite() {
            return Err(invalid("non-finite formula result"));
        }
        Ok(value)
    } else {
        sheet
            .rows
            .get(row)
            .and_then(|items| items.get(col))
            .and_then(|text| text.parse::<f64>().ok())
            .ok_or_else(|| invalid("invalid or non-numeric cell reference"))
    }
}

struct Parser<'a, 'b> {
    input: &'a [u8],
    offset: usize,
    sheet: &'b Sheet,
    formulas: &'b HashMap<String, &'b str>,
    stack: &'b mut Vec<String>,
}

impl Parser<'_, '_> {
    fn skip_space(&mut self) {
        while self
            .input
            .get(self.offset)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.offset += 1;
        }
    }
    fn take(&mut self, byte: u8) -> bool {
        self.skip_space();
        if self.input.get(self.offset) == Some(&byte) {
            self.offset += 1;
            true
        } else {
            false
        }
    }
    #[expect(
        clippy::excessive_nesting,
        reason = "expression parser keeps operator precedence local"
    )]
    fn expression(&mut self) -> Result<f64, ArtifactError> {
        let mut value = self.term()?;
        loop {
            if self.take(b'+') {
                value += self.term()?;
            } else if self.take(b'-') {
                value -= self.term()?;
            } else {
                return Ok(value);
            }
        }
    }
    #[expect(
        clippy::excessive_nesting,
        reason = "term parser keeps multiply and divide local"
    )]
    fn term(&mut self) -> Result<f64, ArtifactError> {
        let mut value = self.factor()?;
        loop {
            if self.take(b'*') {
                value *= self.factor()?;
            } else if self.take(b'/') {
                let divisor = self.factor()?;
                if divisor == 0.0 {
                    return Err(invalid("division by zero"));
                }
                value /= divisor;
            } else {
                return Ok(value);
            }
        }
    }
    #[expect(
        clippy::excessive_nesting,
        reason = "factor parser handles bounded nesting"
    )]
    fn factor(&mut self) -> Result<f64, ArtifactError> {
        if self.take(b'-') {
            return Ok(-self.factor()?);
        }
        if self.take(b'+') {
            return self.factor();
        }
        if self.take(b'(') {
            let value = self.expression()?;
            if !self.take(b')') {
                return Err(invalid("missing closing parenthesis"));
            }
            return Ok(value);
        }
        self.skip_space();
        let start = self.offset;
        while self
            .input
            .get(self.offset)
            .is_some_and(|ch| ch.is_ascii_digit() || *ch == b'.')
        {
            self.offset += 1;
        }
        if self.offset > start {
            let number = std::str::from_utf8(&self.input[start..self.offset])
                .map_err(|_| invalid("invalid number"))?;
            return number.parse::<f64>().map_err(|_| invalid("invalid number"));
        }
        let name = self.identifier()?;
        if self.take(b'(') {
            return self.aggregate(&name);
        }
        evaluate_cell(&name, self.sheet, self.formulas, self.stack)
    }
    fn identifier(&mut self) -> Result<String, ArtifactError> {
        self.skip_space();
        let start = self.offset;
        while self
            .input
            .get(self.offset)
            .is_some_and(u8::is_ascii_alphanumeric)
        {
            self.offset += 1;
        }
        if start == self.offset {
            return Err(invalid("expected cell or function"));
        }
        Ok(std::str::from_utf8(&self.input[start..self.offset])
            .map_err(|_| invalid("invalid identifier"))?
            .to_ascii_uppercase())
    }
    #[expect(
        clippy::excessive_nesting,
        reason = "bounded range evaluation checks each cell"
    )]
    #[expect(
        clippy::cast_precision_loss,
        reason = "ranges are capped at ten thousand cells"
    )]
    fn aggregate(&mut self, function: &str) -> Result<f64, ArtifactError> {
        if !matches!(function, "SUM" | "AVERAGE" | "MIN" | "MAX") {
            return Err(invalid("unsupported function"));
        }
        let first = self.identifier()?;
        let last = if self.take(b':') {
            self.identifier()?
        } else {
            first.clone()
        };
        if !self.take(b')') {
            return Err(invalid("invalid range"));
        }
        let (first_col, first_row) = parse_cell(&first).ok_or_else(|| invalid("invalid range"))?;
        let (last_col, last_row) = parse_cell(&last).ok_or_else(|| invalid("invalid range"))?;
        if first_col > last_col
            || first_row > last_row
            || (last_col - first_col + 1) * (last_row - first_row + 1) > 10_000
        {
            return Err(invalid("range exceeds formula bounds"));
        }
        let mut values = Vec::new();
        for row in first_row..=last_row {
            for col in first_col..=last_col {
                values.push(evaluate_cell(
                    &cell_name(col, row),
                    self.sheet,
                    self.formulas,
                    self.stack,
                )?);
            }
        }
        let result = match function {
            "SUM" => values.iter().sum(),
            "AVERAGE" => values.iter().sum::<f64>() / values.len() as f64,
            "MIN" => values
                .into_iter()
                .reduce(f64::min)
                .ok_or_else(|| invalid("empty range"))?,
            "MAX" => values
                .into_iter()
                .reduce(f64::max)
                .ok_or_else(|| invalid("empty range"))?,
            _ => unreachable!(),
        };
        Ok(result)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "modulo 26 always fits in a byte"
)]
fn cell_name(mut col: usize, row: usize) -> String {
    let mut letters = String::new();
    loop {
        letters.insert(0, (b'A' + (col % 26) as u8) as char);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    format!("{letters}{}", row + 1)
}

#[cfg(test)]
#[path = "formula_tests.rs"]
mod tests;
