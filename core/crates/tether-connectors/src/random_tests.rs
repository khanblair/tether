use crate::random::{pick_index, random_string};

#[test]
fn every_digit_is_picked_by_the_same_number_of_bytes() {
    let mut counts = [0_usize; 10];
    for byte in 0..=255_u8 {
        if let Some(index) = pick_index(byte, 10) {
            counts[index] += 1;
        }
    }
    assert_eq!(counts, [25; 10]);
}

#[test]
fn bytes_past_the_last_whole_multiple_are_thrown_away() {
    assert_eq!(pick_index(249, 10), Some(9));
    assert_eq!(pick_index(250, 10), None);
    assert_eq!(pick_index(255, 10), None);
    assert_eq!(pick_index(255, 256), Some(255));
}

#[test]
fn a_random_string_has_the_length_and_only_alphabet_characters() {
    let text = random_string(200, b"ab7").unwrap();
    assert_eq!(text.len(), 200);
    assert!(text.chars().all(|c| matches!(c, 'a' | 'b' | '7')));
}

#[test]
fn two_random_strings_differ() {
    let first = random_string(24, b"abcdefghijklmnopqrstuvwxyz").unwrap();
    let second = random_string(24, b"abcdefghijklmnopqrstuvwxyz").unwrap();
    assert_ne!(first, second);
}

#[test]
fn an_empty_or_oversized_alphabet_makes_no_string() {
    assert_eq!(random_string(6, b""), None);
    assert_eq!(random_string(6, &[b'a'; 257]), None);
    assert_eq!(random_string(0, b"abc"), Some(String::new()));
}
