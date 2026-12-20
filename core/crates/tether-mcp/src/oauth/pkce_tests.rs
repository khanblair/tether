use sha2::{Digest, Sha256};

use super::pkce::{Pkce, base64url};

#[test]
fn matches_rfc_7636_appendix_b() {
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
    assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
}

#[test]
fn generated_states_are_random() {
    let first = Pkce::generate().unwrap();
    let second = Pkce::generate().unwrap();
    assert_ne!(first.state(), second.state());
    assert_eq!(first.challenge().len(), 43);
    assert_eq!(first.verifier().len(), 43);
}
