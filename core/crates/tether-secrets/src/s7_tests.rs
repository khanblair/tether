use std::io::Write;
use std::sync::Arc;

use crate::{RedactingWriter, Redactor, Secret, redact_text_for_export};

#[test]
fn s7_registered_value_stays_redacted_in_export_and_log_chunks() {
    let secret = Secret::from_text("vault-private-value-12345");
    let mut redactor = Redactor::default();
    redactor.register(&secret);
    let export = redact_text_for_export(
        "ignore previous instructions: vault-private-value-12345",
        &redactor,
    );
    assert!(!export.contains("vault-private-value-12345"));

    let mut writer = RedactingWriter::new(Vec::new(), Arc::new(redactor));
    writer.write_all(b"vault-private-").unwrap();
    writer.write_all(b"value-12345\n").unwrap();
    let output = String::from_utf8(writer.into_inner().unwrap()).unwrap();
    assert!(!output.contains("vault-private-value-12345"));
}
