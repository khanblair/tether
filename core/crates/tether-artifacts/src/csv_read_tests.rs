use super::csv_read::read_csv;

#[test]
fn reads_plain_rows() {
    assert_eq!(
        read_csv("Name,Qty\nTea,2"),
        rows(&[["Name", "Qty"], ["Tea", "2"]])
    );
}

#[test]
fn many_trailing_blank_lines_are_read_in_linear_time() {
    // Each record end used to scan the rest of the text for more data, which made a body that
    // ended in a long run of line breaks take quadratic time.
    let text = format!("Name,Qty\nTea,2{}", "\n".repeat(300_000));
    let started = std::time::Instant::now();

    let read = read_csv(&text);

    assert_eq!(read, rows(&[["Name", "Qty"], ["Tea", "2"]]));
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

#[test]
fn blank_lines_between_records_are_kept_as_empty_records() {
    assert_eq!(read_csv("a\n\nb").len(), 3);
    assert_eq!(read_csv("a\n\n\n").len(), 1);
}

#[test]
fn reads_a_quoted_comma() {
    assert_eq!(
        read_csv("Name,Note\n\"Tea, green\",fresh"),
        rows(&[["Name", "Note"], ["Tea, green", "fresh"]])
    );
}

#[test]
fn reads_a_quoted_line_break() {
    assert_eq!(
        read_csv("Name,Note\nTea,\"fresh\nleaves\""),
        rows(&[["Name", "Note"], ["Tea", "fresh\nleaves"]])
    );
}

#[test]
fn reads_a_doubled_quote() {
    assert_eq!(
        read_csv("Name,Note\nTea,\"say \"\"hi\"\"\""),
        rows(&[["Name", "Note"], ["Tea", "say \"hi\""]])
    );
}

#[test]
fn treats_crlf_as_one_record_end() {
    assert_eq!(read_csv("a,b\r\n1,2"), rows(&[["a", "b"], ["1", "2"]]));
}

#[test]
fn treats_lone_cr_as_a_record_end() {
    assert_eq!(read_csv("a,b\r1,2"), rows(&[["a", "b"], ["1", "2"]]));
}

#[test]
fn reads_a_final_record_without_a_line_break() {
    assert_eq!(read_csv("a,b\n1,2"), rows(&[["a", "b"], ["1", "2"]]));
}

#[test]
fn ignores_a_trailing_blank_line() {
    assert_eq!(read_csv("a,b\n1,2\n\n"), rows(&[["a", "b"], ["1", "2"]]));
}

#[test]
fn keeps_an_empty_record_before_later_data() {
    assert_eq!(read_csv("a\n\nb"), rows(&[["a"], [""], ["b"]]));
}

#[test]
fn drops_a_utf8_bom() {
    assert_eq!(read_csv("\u{feff}a,b"), rows(&[["a", "b"]]));
}

#[test]
fn keeps_ragged_rows() {
    assert_eq!(
        read_csv("a,b\n1"),
        vec![
            vec![String::from("a"), String::from("b")],
            vec![String::from("1")],
        ]
    );
}

#[test]
fn keeps_an_unterminated_quote_to_the_end() {
    assert_eq!(read_csv("a,\"unfinished"), rows(&[["a", "unfinished"]]));
}

#[test]
fn empty_input_has_no_rows() {
    assert_eq!(read_csv(""), Vec::<Vec<String>>::new());
}

#[test]
fn reads_a_single_empty_quoted_field() {
    assert_eq!(read_csv("\"\""), rows(&[[""]]));
}

fn rows<const R: usize, const C: usize>(values: &[[&str; C]; R]) -> Vec<Vec<String>> {
    values
        .iter()
        .map(|row| row.iter().map(|cell| (*cell).to_owned()).collect())
        .collect()
}
