use crate::Store;

#[test]
fn connector_links_can_be_added_listed_touched_and_removed() {
    let store = Store::open_in_memory().unwrap();

    store.link_chat("telegram", "chat-1", "Work", 10).unwrap();
    assert!(store.is_linked("telegram", "chat-1").unwrap());
    assert_eq!(store.list_links("telegram").unwrap().len(), 1);

    store.touch_link("telegram", "chat-1", 20).unwrap();
    let link = &store.list_links("telegram").unwrap()[0];
    assert_eq!(link.last_seen_ms, Some(20));

    store.unlink_chat("telegram", "chat-1").unwrap();
    assert!(!store.is_linked("telegram", "chat-1").unwrap());
}

#[test]
fn connector_links_keep_connectors_separate() {
    let store = Store::open_in_memory().unwrap();
    store
        .link_chat("telegram", "same-chat", "Telegram", 1)
        .unwrap();
    store
        .link_chat("discord", "same-chat", "Discord", 2)
        .unwrap();

    assert_eq!(store.list_links("telegram").unwrap().len(), 1);
    assert_eq!(store.list_links("discord").unwrap().len(), 1);
}

#[test]
fn migration_twenty_six_creates_connector_links() {
    assert_eq!(
        Store::open_in_memory().unwrap().schema_version().unwrap(),
        26
    );
}
