use super::*;
use crate::test_support::store;

#[test]
#[expect(
    clippy::excessive_nesting,
    reason = "the template assertion checks each kind's payload"
)]
fn templates_exactly_ten() {
    assert_eq!(starter_templates().len(), 10);
    let store = store();
    for template in templates() {
        let first = store.create_from_template(template.id, None).unwrap();
        let second = store.create_from_template(template.id, None).unwrap();
        assert_ne!(first.id, second.id);
        assert_eq!(first.kind, template.kind);
        assert_eq!(first.payload, second.payload);
        assert_eq!(store.get(&first.id).unwrap().payload, first.payload);
        if template.id == "data-metrics-dashboard" {
            let ArtifactPayload::Data(data) = &first.payload else {
                panic!("metrics template changed type")
            };
            assert_eq!(data.view, "chart");
        }
    }
    assert!(store.create_from_template("unknown", None).is_err());
}
