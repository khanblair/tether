use std::sync::Arc;

use super::super::registry::{PrepareContext, PreparedCall, ToolRegistry};
use super::tests::Fake;
use crate::permissions::Effect;

fn registry_for(name: &'static str) -> ToolRegistry {
    ToolRegistry::new(vec![Arc::new(Fake { name })]).unwrap()
}

fn prepare_call(registry: &ToolRegistry, name: &str) -> PreparedCall {
    let root = tempfile::tempdir().unwrap();
    let guard = tether_workspace::PathGuard::new(root.path()).unwrap();
    registry
        .prepare(name, "{}", &PrepareContext { guard: &guard })
        .unwrap()
}

#[test]
fn namespaced_tool_name_uses_the_owned_tool() {
    let registry = registry_for("artifact_create");

    let plain = prepare_call(&registry, "artifact_create");
    let namespaced = prepare_call(&registry, "google:artifact_create");

    assert_eq!(namespaced.tool, "artifact_create");
    assert_eq!(namespaced.effect, plain.effect);
    assert_eq!(namespaced.target, plain.target);
}

#[test]
fn canonical_name_resolves_an_owned_prefixed_tool() {
    let registry = registry_for("artifact_create");

    let name = registry.canonical_name("google:artifact_create");

    assert_eq!(name, "artifact_create");
}

#[test]
fn canonical_name_preserves_names_that_do_not_resolve() {
    let registry = registry_for("artifact_create");
    let owned_colon_registry = registry_for("x:y");

    let names = [
        "artifact_create",
        "google:no_such_tool",
        "a:artifact_create:b",
        "Google:artifact_create",
        ":artifact_create",
    ];

    for name in names {
        assert_eq!(registry.canonical_name(name), name);
    }
    assert_eq!(owned_colon_registry.canonical_name("x:y"), "x:y");
}

#[test]
fn unknown_namespaced_tool_keeps_the_sent_name() {
    let registry = registry_for("artifact_create");

    let call = prepare_call(&registry, "google:no_such_tool");

    assert_eq!(call.tool, "google:no_such_tool");
    assert_eq!(call.effect, Effect::Unknown);
}

#[test]
fn multiple_colons_are_not_rewritten() {
    let registry = registry_for("artifact_create");

    let call = prepare_call(&registry, "a:artifact_create:b");

    assert_eq!(call.tool, "a:artifact_create:b");
    assert_eq!(call.effect, Effect::Unknown);
}

#[test]
fn an_owned_colon_name_is_not_rewritten() {
    let registry = registry_for("x:y");

    let call = prepare_call(&registry, "x:y");

    assert_eq!(call.tool, "x:y");
    assert_eq!(call.effect, Effect::Internal);
    assert_eq!(call.target, "fake");
}

#[test]
fn uppercase_prefix_is_unknown() {
    let registry = registry_for("artifact_create");

    let call = prepare_call(&registry, "Google:artifact_create");

    assert_eq!(call.tool, "Google:artifact_create");
    assert_eq!(call.effect, Effect::Unknown);
}

#[test]
fn empty_prefix_is_unknown() {
    let registry = registry_for("artifact_create");

    let call = prepare_call(&registry, ":artifact_create");

    assert_eq!(call.tool, ":artifact_create");
    assert_eq!(call.effect, Effect::Unknown);
}
