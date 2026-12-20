use serde_json::{Map, Value};

use super::{ParsedServer, read_slots, set_problem};

pub(super) fn parse_stdio(
    object: &Map<String, Value>,
    server: &mut ParsedServer,
    variables: &mut Vec<String>,
) {
    match object.get("command").and_then(Value::as_str) {
        Some(command) => server.command = Some(command.to_owned()),
        None if object.contains_key("command") => {
            set_problem(&mut server.problem, "MCP stdio command must be a string");
        }
        None => {}
    }
    if let Some(args) = object.get("args") {
        let Some(args) = args.as_array() else {
            set_problem(&mut server.problem, "MCP stdio args must be an array");
            return;
        };
        if args.iter().all(Value::is_string) {
            server.args = args
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
        } else {
            set_problem(&mut server.problem, "MCP stdio args must be strings");
        }
    }
    let (env, problem) = read_slots(
        object.get("env"),
        "environment",
        variables,
        &mut server.notes,
    );
    server.env = env;
    if let Some(problem) = problem {
        set_problem(&mut server.problem, &problem);
    }
}
