//! HTML cleanup and readable text conversion.

use crate::fetch::FetchError;

pub(crate) fn html_text(html: &str) -> Result<String, FetchError> {
    let clean = remove_blocks(html, "script");
    let clean = remove_blocks(&clean, "style");
    let rendered = html2text::from_read(clean.as_bytes(), 100).map_err(|_| FetchError::Decode)?;
    Ok(convert_footnotes(&rendered))
}

pub(crate) fn html_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<title>")? + 7;
    let end = lower[start..].find("</title>")? + start;
    Some(html[start..end].trim().to_owned())
}

fn remove_blocks(input: &str, tag: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let start = format!("<{tag}");
    let end = format!("</{tag}>");
    let mut output = String::new();
    let mut cursor = 0;
    while let Some(relative) = lower[cursor..].find(&start) {
        let begin = cursor + relative;
        output.push_str(&input[cursor..begin]);
        let Some(close) = lower[begin..].find(&end) else {
            return output;
        };
        cursor = begin + close + end.len();
    }
    output.push_str(&input[cursor..]);
    output
}

fn convert_footnotes(rendered: &str) -> String {
    let mut definitions = std::collections::HashMap::new();
    let mut content = String::new();
    for line in rendered.lines() {
        if let Some((key, url)) = line
            .strip_prefix('[')
            .and_then(|line| line.split_once("]: "))
        {
            definitions.insert(key.to_owned(), url.to_owned());
        } else {
            content.push_str(line);
            content.push('\n');
        }
    }
    convert_references(&content, &definitions)
        .trim_end()
        .to_owned()
}

fn convert_references(
    text: &str,
    definitions: &std::collections::HashMap<String, String>,
) -> String {
    let mut converter = ReferenceConverter {
        text,
        bytes: text.as_bytes(),
        definitions,
        result: String::with_capacity(text.len()),
    };
    let mut source_start = 0;
    let mut label_start = None;
    let mut cursor = 0;
    while cursor < converter.bytes.len() {
        if converter.bytes[cursor] == b'[' {
            label_start = Some(cursor);
            cursor += 1;
            continue;
        }
        if let Some(next_source_start) =
            converter.append_reference(cursor, label_start, source_start)
        {
            source_start = next_source_start;
            label_start = None;
            cursor = source_start;
            continue;
        }
        cursor += 1;
    }
    converter.result.push_str(&text[source_start..]);
    converter.result
}

struct ReferenceConverter<'a> {
    text: &'a str,
    bytes: &'a [u8],
    definitions: &'a std::collections::HashMap<String, String>,
    result: String,
}

impl ReferenceConverter<'_> {
    fn append_reference(
        &mut self,
        cursor: usize,
        label_start: Option<usize>,
        source_start: usize,
    ) -> Option<usize> {
        if self.bytes[cursor] != b']' || self.bytes.get(cursor + 1) != Some(&b'[') {
            return None;
        }
        let key_start = cursor + 2;
        let key_end = key_start + self.text[key_start..].find(']')?;
        let start = label_start?;
        let key = &self.text[key_start..key_end];
        let url = self.definitions.get(key)?;
        let result = &mut self.result;
        result.push_str(&self.text[source_start..start]);
        result.push_str(&self.text[start + 1..cursor]);
        result.push_str(" (");
        result.push_str(url);
        result.push(')');
        Some(key_end + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::convert_footnotes;
    use std::collections::HashMap;
    use std::fmt::Write;
    use std::time::{Duration, Instant};

    #[test]
    fn converts_a_reference_at_the_start() {
        assert_matches_legacy("[start][one]\n[one]: https://one.example\n");
    }

    #[test]
    fn converts_a_reference_at_the_end() {
        assert_matches_legacy("Intro\n[end][two]\n[two]: https://two.example\n");
    }

    #[test]
    fn converts_two_references_with_one_key() {
        assert_matches_legacy("[first][key] and [second][key]\n[key]: https://example.test\n");
    }

    #[test]
    fn keeps_an_unknown_key() {
        assert_matches_legacy("[label][missing]\n[other]: https://other.test\n");
    }

    #[test]
    fn converts_an_empty_label() {
        assert_matches_legacy("[][empty]\n[empty]: https://empty.test\n");
    }

    #[test]
    fn keeps_the_existing_nested_bracket_behavior() {
        assert_matches_legacy("[[nested]][key]\n[key]: https://nested.test\n");
    }

    #[test]
    fn converts_50_000_distinct_references_in_one_pass() {
        let count = 50_000;
        let mut rendered = String::new();
        for index in 0..count {
            writeln!(rendered, "[label-{index}][key-{index}]").unwrap();
        }
        for index in 0..count {
            writeln!(rendered, "[key-{index}]: https://example.test/{index}").unwrap();
        }

        let started = Instant::now();
        let output = convert_footnotes(&rendered);

        assert!(started.elapsed() < Duration::from_secs(10));
        assert!(output.starts_with("label-0 (https://example.test/0)"));
        assert!(output.contains("label-25000 (https://example.test/25000)"));
        assert!(output.ends_with("label-49999 (https://example.test/49999)"));
    }

    fn assert_matches_legacy(rendered: &str) {
        assert_eq!(
            convert_footnotes(rendered),
            legacy_convert_footnotes(rendered)
        );
    }

    fn legacy_convert_footnotes(rendered: &str) -> String {
        let mut definitions = HashMap::new();
        let mut content = String::new();
        for line in rendered.lines() {
            append_legacy_line(line, &mut definitions, &mut content);
        }
        let mut result = content;
        for (key, url) in definitions {
            result = legacy_replace_reference(&result, &key, &url);
        }
        result.trim_end().to_owned()
    }

    fn legacy_definition(line: &str) -> Option<(&str, &str)> {
        line.strip_prefix('[')
            .and_then(|line| line.split_once("]: "))
    }

    fn append_legacy_line(
        line: &str,
        definitions: &mut HashMap<String, String>,
        content: &mut String,
    ) {
        if let Some((key, url)) = legacy_definition(line) {
            definitions.insert(key.to_owned(), url.to_owned());
        } else {
            content.push_str(line);
            content.push('\n');
        }
    }

    fn legacy_replace_reference(text: &str, key: &str, url: &str) -> String {
        let marker = format!("][{key}]");
        let mut result = text.to_owned();
        let mut search_from = 0;
        while let Some((label_start, end, replacement, next_search)) =
            legacy_replacement(&result, search_from, &marker, url)
        {
            result.replace_range(label_start..end, &replacement);
            search_from = next_search;
        }
        result
    }

    fn legacy_replacement(
        text: &str,
        search_from: usize,
        marker: &str,
        url: &str,
    ) -> Option<(usize, usize, String, usize)> {
        let marker_start = search_from + text[search_from..].find(marker)?;
        let label_start = text[..marker_start].rfind('[')?;
        let end = marker_start + marker.len();
        let label = &text[label_start + 1..marker_start];
        Some((
            label_start,
            end,
            format!("{label} ({url})"),
            label_start + 1,
        ))
    }
}
