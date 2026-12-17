/// Reads the CSV body used by table artifacts.
pub(crate) fn read_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let chars = text.chars().collect::<Vec<_>>();
    let mut state = CsvState {
        at_field_start: true,
        last_data: chars
            .iter()
            .rposition(|character| !is_record_end(*character)),
        ..CsvState::default()
    };
    let mut index = 0;

    while index < chars.len() {
        let character = chars[index];
        if state.in_quotes {
            read_quoted_character(&chars, &mut index, &mut state);
        } else if state.closed_quote {
            read_after_quote(&chars, &mut index, &mut state);
        } else if state.at_field_start && character == '"' {
            state.in_quotes = true;
            state.at_field_start = false;
            index += 1;
        } else if character == ',' {
            state.row.push(std::mem::take(&mut state.field));
            state.at_field_start = true;
            index += 1;
        } else if is_record_end(character) {
            end_record(&mut state, &chars, index);
            state.at_field_start = true;
            index = next_record_index(&chars, index);
        } else {
            state.field.push(character);
            state.at_field_start = false;
            index += 1;
        }
    }

    finish_csv(&mut state);
    state.rows
}

#[derive(Default)]
struct CsvState {
    rows: Vec<Vec<String>>,
    row: Vec<String>,
    field: String,
    in_quotes: bool,
    at_field_start: bool,
    closed_quote: bool,
    /// Index of the last character that is not a line break, found once so a record end is a
    /// lookup and not a scan of the rest of the text.
    last_data: Option<usize>,
}

fn read_quoted_character(chars: &[char], index: &mut usize, state: &mut CsvState) {
    let character = chars[*index];
    if character == '"' && chars.get(*index + 1) == Some(&'"') {
        state.field.push('"');
        *index += 2;
    } else if character == '"' {
        state.in_quotes = false;
        state.closed_quote = true;
        *index += 1;
    } else {
        state.field.push(character);
        *index += 1;
    }
}

fn read_after_quote(chars: &[char], index: &mut usize, state: &mut CsvState) {
    let character = chars[*index];
    if character == ',' {
        state.row.push(std::mem::take(&mut state.field));
        state.at_field_start = true;
        state.closed_quote = false;
        *index += 1;
    } else if is_record_end(character) {
        end_record(state, chars, *index);
        state.at_field_start = true;
        state.closed_quote = false;
        *index = next_record_index(chars, *index);
    } else {
        state.field.push(character);
        state.closed_quote = false;
        state.at_field_start = false;
        *index += 1;
    }
}

fn end_record(state: &mut CsvState, chars: &[char], index: usize) {
    state.row.push(std::mem::take(&mut state.field));
    let next = next_record_index(chars, index);
    let has_future_data = state.last_data.is_some_and(|last| last >= next);
    if state.row.iter().any(|value| !value.is_empty()) || state.rows.is_empty() || has_future_data {
        state.rows.push(std::mem::take(&mut state.row));
    } else {
        state.row.clear();
    }
}

fn finish_csv(state: &mut CsvState) {
    if !state.field.is_empty() || !state.row.is_empty() || state.in_quotes || state.closed_quote {
        state.row.push(std::mem::take(&mut state.field));
    }
    if !state.row.is_empty() {
        state.rows.push(std::mem::take(&mut state.row));
    }
}

fn next_record_index(chars: &[char], index: usize) -> usize {
    if chars[index] == '\r' && chars.get(index + 1) == Some(&'\n') {
        index + 2
    } else {
        index + 1
    }
}

fn is_record_end(character: char) -> bool {
    matches!(character, '\r' | '\n')
}
