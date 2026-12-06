use super::*;

fn shared_vault(dir: &tempfile::TempDir) -> Arc<SecretVault> {
    SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    )
}

fn fake_named(name: &str) -> Arc<FakeChat> {
    FakeChat::new(Ok(ConnectorInfo {
        display_name: name.into(),
    }))
}

#[test]
fn a_result_goes_only_to_the_chats_of_its_own_connector() {
    let dir = tempfile::tempdir().unwrap();
    let vault = shared_vault(&dir);
    let database = dir.path().join("tether.db");
    let telegram_fake = fake_named("@telegram_bot");
    let discord_fake = fake_named("discord-bot");
    let telegram = runtime_for_kind(
        ConnectorKind::Telegram,
        &database,
        Arc::clone(&vault),
        Arc::clone(&telegram_fake),
    );
    let discord = runtime_for_kind(
        ConnectorKind::Discord,
        &database,
        Arc::clone(&vault),
        Arc::clone(&discord_fake),
    );
    pair_named(&telegram, &telegram_fake, "telegram-chat");
    pair_named(&discord, &discord_fake, "discord-chat");
    let before_telegram = telegram_fake.sends().len();
    let before_discord = discord_fake.sends().len();

    discord.announce_result("Session".into(), "completed".into(), "done".into());

    assert_eq!(telegram_fake.sends().len(), before_telegram);
    let sent = discord_fake.sends();
    assert_eq!(sent.len(), before_discord + 1);
    assert_eq!(sent.last().unwrap().chat, ChatId("discord-chat".into()));
}

#[test]
fn an_approval_goes_only_to_the_chats_of_its_own_connector() {
    let dir = tempfile::tempdir().unwrap();
    let vault = shared_vault(&dir);
    let database = dir.path().join("tether.db");
    let telegram_fake = fake_named("@telegram_bot");
    let discord_fake = fake_named("discord-bot");
    let telegram = runtime_for_kind(
        ConnectorKind::Telegram,
        &database,
        Arc::clone(&vault),
        Arc::clone(&telegram_fake),
    );
    let discord = runtime_for_kind(
        ConnectorKind::Discord,
        &database,
        Arc::clone(&vault),
        Arc::clone(&discord_fake),
    );
    pair_named(&telegram, &telegram_fake, "telegram-chat");
    pair_named(&discord, &discord_fake, "discord-chat");
    let before_telegram = telegram_fake.sends().len();

    discord.announce_approval(
        "Session".into(),
        "write_file".into(),
        "src/lib.rs".into(),
        "session-1".into(),
        "call-1".into(),
    );

    assert_eq!(telegram_fake.sends().len(), before_telegram);
    assert_eq!(
        discord_fake.sends().last().unwrap().chat,
        ChatId("discord-chat".into())
    );
}

#[test]
fn a_connector_is_configured_only_by_its_own_token() {
    let dir = tempfile::tempdir().unwrap();
    let vault = shared_vault(&dir);
    let database = dir.path().join("tether.db");
    let discord = runtime_for_kind(
        ConnectorKind::Discord,
        &database,
        Arc::clone(&vault),
        fake_named("discord-bot"),
    );
    let telegram = runtime_for_kind(
        ConnectorKind::Telegram,
        &database,
        Arc::clone(&vault),
        fake_named("@telegram_bot"),
    );
    vault.put(TELEGRAM_TOKEN_REFERENCE, TOKEN).unwrap();

    assert!(telegram.status().configured);
    assert!(!discord.status().configured);

    vault.put(DISCORD_TOKEN_REFERENCE, DISCORD_TOKEN).unwrap();
    vault.delete(TELEGRAM_TOKEN_REFERENCE).unwrap();

    assert!(discord.status().configured);
    assert!(!telegram.status().configured);
}
