use super::ParsedServer;

pub(super) fn saved_field_problem(server: &ParsedServer) -> Option<String> {
    if server
        .command
        .as_deref()
        .is_some_and(|value| value.contains("${"))
    {
        return Some(problem("the command"));
    }
    if server.args.iter().any(|value| value.contains("${")) {
        return Some(problem("an argument"));
    }
    if server
        .headers
        .iter()
        .any(|slot| slot.name.contains("${") || slot_value_has_unusable_placeholder(slot))
    {
        return Some(problem("a header"));
    }
    if server.env.iter().any(slot_value_has_unusable_placeholder) {
        return Some(problem("an environment value"));
    }
    None
}

fn problem(field: &str) -> String {
    format!("A placeholder in {field} cannot be used by Tether.")
}

fn slot_value_has_unusable_placeholder(slot: &super::ParsedSlot) -> bool {
    slot.value
        .as_deref()
        .is_some_and(|value| value.contains("${"))
}

pub(super) fn problem_for_kind(kind: &str) -> String {
    let field = if kind == "environment" {
        "an environment value"
    } else {
        "a header"
    };
    format!("A placeholder in {field} cannot be used by Tether.")
}

pub(super) fn reason_for_value(kind: &str, value: &str, reason: String) -> String {
    if value.contains("${") {
        problem_for_kind(kind)
    } else {
        reason
    }
}
