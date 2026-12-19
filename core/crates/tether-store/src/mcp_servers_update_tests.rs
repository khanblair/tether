use super::*;

fn update(name: &str) -> McpServerUpdate {
    McpServerUpdate {
        name: name.to_owned(),
        url: "https://new.test/mcp/${TOKEN}".to_owned(),
        command: None,
        args_json: None,
        headers: vec![("Authorization".to_owned(), "new-header".to_owned())],
        env: vec![("TOKEN".to_owned(), "new-env".to_owned())],
        url_secrets: vec![("TOKEN".to_owned(), "new-url".to_owned())],
    }
}

#[test]
fn in_place_update_keeps_identity_enabled_creation_and_tool_settings() {
    let store = Store::open_in_memory().unwrap();
    let server = store
        .create_mcp_server("docs", "https://old.test", false, 42)
        .unwrap();
    store
        .set_mcp_tool_setting(&server.id, "read", false, "auto")
        .unwrap();

    store
        .update_mcp_server(&server.id, &update("renamed"))
        .unwrap();

    let saved = store.load_mcp_server(&server.id).unwrap().unwrap();
    assert_eq!(saved.id, server.id);
    assert_eq!(saved.name, "renamed");
    assert!(!saved.enabled);
    assert_eq!(saved.created_at, 42);
    assert_eq!(saved.url, "https://new.test/mcp/${TOKEN}");
    assert_eq!(
        store.mcp_tool_settings(&server.id).unwrap()[0],
        McpToolSettingRecord {
            server_id: server.id.clone(),
            tool_name: "read".to_owned(),
            enabled: false,
            approval: "auto".to_owned(),
        }
    );
}

#[test]
fn replacing_all_groups_rolls_back_when_a_row_name_is_duplicated() {
    let mut store = Store::open_in_memory().unwrap();
    let server = store
        .create_mcp_server("docs", "https://old.test", true, 7)
        .unwrap();
    store
        .replace_mcp_server_config(
            &server.id,
            &McpServerUpdate {
                name: "old-name".into(),
                url: "https://old.test/${OLD}".into(),
                command: None,
                args_json: None,
                headers: vec![("Old-Header".into(), "old-header-ref".into())],
                env: vec![("OLD_ENV".into(), "old-env-ref".into())],
                url_secrets: vec![("OLD".into(), "old-url-ref".into())],
            },
        )
        .unwrap();

    let mut failed = update("new-name");
    failed
        .headers
        .push(("Authorization".into(), "duplicate".into()));
    assert!(
        store
            .replace_mcp_server_config(&server.id, &failed)
            .is_err()
    );

    let saved = store.load_mcp_server(&server.id).unwrap().unwrap();
    assert_eq!(saved.name, "old-name");
    assert_eq!(saved.url, "https://old.test/${OLD}");
    assert_eq!(
        store.mcp_server_headers(&server.id).unwrap()[0].header_name,
        "Old-Header"
    );
    assert_eq!(
        store.mcp_server_env(&server.id).unwrap()[0].env_name,
        "OLD_ENV"
    );
    assert_eq!(
        store.mcp_server_url_secrets(&server.id).unwrap()[0].name,
        "OLD"
    );
}

#[test]
fn url_secret_rows_cascade_when_the_server_is_deleted() {
    let mut store = Store::open_in_memory().unwrap();
    let server = store
        .create_mcp_server("docs", "https://old.test", true, 1)
        .unwrap();
    store
        .replace_mcp_server_url_secrets(&server.id, &[("TOKEN".into(), "secret-ref".into())])
        .unwrap();

    store.delete_mcp_server(&server.id).unwrap();

    assert_eq!(
        store.mcp_server_url_secrets(&server.id).unwrap(),
        Vec::<McpServerUrlSecretRecord>::new()
    );
}

#[test]
fn migration_0031_creates_the_url_secret_table() {
    let store = Store::open_in_memory().unwrap();
    let table_count: u32 = store
        .conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'mcp_server_url_secrets'",
            [],
            |row| row.get(0),
        )
        .unwrap();

    assert_eq!(store.schema_version().unwrap(), 31);
    assert_eq!(table_count, 1);
}
