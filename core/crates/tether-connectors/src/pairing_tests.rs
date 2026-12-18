use super::{ChatId, PairOutcome, Pairing};

const NOW: u64 = 1_000_000;

#[test]
fn pairing_code_is_six_digits_and_pairs_once() {
    let mut pairing = Pairing::default();
    let code = pairing.new_code(NOW).unwrap();
    let chat = ChatId("private-chat".into());

    assert_eq!(code.len(), 6);
    assert!(code.bytes().all(|byte| byte.is_ascii_digit()));
    assert_eq!(pairing.try_pair(&code, &chat, NOW), PairOutcome::Paired);
    assert_eq!(pairing.try_pair(&code, &chat, NOW), PairOutcome::NoCode);
}

#[test]
fn pairing_code_expires_at_ten_minutes() {
    let mut pairing = Pairing::default();
    let code = pairing.new_code(NOW).unwrap();

    assert_eq!(
        pairing.try_pair(&code, &ChatId("chat".into()), NOW + 600_000),
        PairOutcome::Expired
    );
}

#[test]
fn five_wrong_codes_lock_pairing_and_refuse_the_right_code() {
    let mut pairing = Pairing::default();
    let code = pairing.new_code(NOW).unwrap();
    let chat = ChatId("chat".into());

    for _ in 0..4 {
        assert_eq!(
            pairing.try_pair("000000", &chat, NOW),
            PairOutcome::WrongCode
        );
    }
    assert_eq!(
        pairing.try_pair("000000", &chat, NOW),
        PairOutcome::Locked {
            until_ms: NOW + 600_000
        }
    );
    assert_eq!(
        pairing.try_pair(&code, &chat, NOW + 1),
        PairOutcome::Locked {
            until_ms: NOW + 600_000
        }
    );
}

#[test]
fn wrong_codes_in_one_chat_do_not_lock_another_chat() {
    let mut pairing = Pairing::default();
    let code = pairing.new_code(NOW).unwrap();
    let first_chat = ChatId("first-chat".into());
    let second_chat = ChatId("second-chat".into());

    for _ in 0..5 {
        let _ = pairing.try_pair("000000", &first_chat, NOW);
    }
    assert_eq!(
        pairing.try_pair("000000", &second_chat, NOW),
        PairOutcome::WrongCode
    );
    assert_eq!(
        pairing.try_pair(&code, &second_chat, NOW),
        PairOutcome::Paired
    );
}

#[test]
fn pairing_lock_ends_with_the_code_lifetime() {
    let mut pairing = Pairing::default();
    let code = pairing.new_code(NOW).unwrap();
    let chat = ChatId("chat".into());

    for _ in 0..5 {
        let _ = pairing.try_pair("000000", &chat, NOW + 599_000);
    }

    assert_eq!(
        pairing.try_pair(&code, &chat, NOW + 599_001),
        PairOutcome::Locked {
            until_ms: NOW + 600_000
        }
    );
}
