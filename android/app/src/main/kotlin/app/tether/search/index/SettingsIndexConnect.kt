package app.tether.search.index

import app.tether.R
import app.tether.nav.MEMORY_ROUTE
import app.tether.nav.SETTINGS_CONNECTORS_ROUTE
import app.tether.nav.SETTINGS_DISCORD_ROUTE
import app.tether.nav.SETTINGS_GOOGLE_ROUTE
import app.tether.nav.SETTINGS_MCP_ROUTE
import app.tether.nav.SETTINGS_TELEGRAM_ROUTE
import app.tether.nav.SKILLS_MEMORY_ROUTE
import app.tether.nav.SKILLS_ROUTE
import app.tether.nav.SKILL_INSTALL_ROUTE
import app.tether.nav.VAULT_LINT_ROUTE
import app.tether.nav.VAULT_NEW_ROUTE
import app.tether.nav.VAULT_ROUTE
import app.tether.nav.VAULT_SYNC_ROUTE
import app.tether.search.SettingsEntry

// Section aliases, so each entry below fits on one line.
private val connectorsTitle = R.string.connectors_title
private val skillsMemoryTitle = R.string.settings_area_skills_title
private val skillsTitle = R.string.skills_title
private val mcpTitle = R.string.mcp_title
private val memoryTitle = R.string.memory_title
private val vaultTitle = R.string.vault_title
private val vaultNewTitle = R.string.vault_new_title
private val vaultSyncTitle = R.string.vault_sync_title
private val googleTitle = R.string.google_title

/** One row of a screen: its title, its route, the section it sits in, and extra words or null. */
private fun entry(
    title: Int,
    route: String,
    section: Int,
    words: Int? = null,
): SettingsEntry = SettingsEntry(title = title, route = route, section = section, words = words)

/** The rows of one screen. Each row's section is the screen's own title. */
private fun rows(
    route: String,
    section: Int,
    vararg items: Pair<Int, Int?>,
): List<SettingsEntry> = items.map { (title, words) -> entry(title, route, section, words) }

/** One chat connector screen (Telegram or Discord): its entry under Connectors, then its rows. */
private fun chatConnector(
    title: Int,
    route: String,
    serviceSwitch: Int,
    words: Int,
): List<SettingsEntry> =
    listOf(entry(title, route, connectorsTitle, words)) +
        rows(
            route,
            title,
            R.string.connectors_setup_title to null,
            R.string.connectors_token_section to null,
            R.string.connectors_token_label to R.string.search_words_connectors_token,
            R.string.connectors_token_reveal to null,
            R.string.connectors_token_paste to null,
            R.string.connectors_test_and_save to null,
            R.string.connectors_pair_title to null,
            R.string.connectors_pair_button to R.string.search_words_connectors_pair,
            R.string.connectors_chats_title to null,
            R.string.connectors_service_section to null,
            serviceSwitch to R.string.search_words_connectors_service,
            R.string.connectors_remove to R.string.search_words_connectors_remove,
            R.string.connectors_remove_title to null,
        )

/** The Connectors list: its own entry, then its two section headings. */
private val connectorsHubEntries: List<SettingsEntry> =
    listOf(
        entry(
            connectorsTitle,
            SETTINGS_CONNECTORS_ROUTE,
            R.string.settings_section_connections,
            R.string.search_words_connect_hub,
        ),
    ) +
        rows(
            SETTINGS_CONNECTORS_ROUTE,
            connectorsTitle,
            R.string.connectors_section_chat to null,
            R.string.connectors_section_files to null,
        )

private val telegramEntries: List<SettingsEntry> =
    chatConnector(
        title = R.string.connectors_telegram_title,
        route = SETTINGS_TELEGRAM_ROUTE,
        serviceSwitch = R.string.connectors_service_switch,
        words = R.string.search_words_telegram_screen,
    )

private val discordEntries: List<SettingsEntry> =
    chatConnector(
        title = R.string.connectors_discord_title,
        route = SETTINGS_DISCORD_ROUTE,
        serviceSwitch = R.string.connectors_discord_service_switch,
        words = R.string.search_words_discord_screen,
    )

/**
 * The Google screen and its rows. The Google row on the Connectors list opens this screen, so
 * that row is not listed again.
 */
private val googleEntries: List<SettingsEntry> =
    listOf(
        entry(
            googleTitle,
            SETTINGS_GOOGLE_ROUTE,
            connectorsTitle,
            R.string.search_words_google_screen,
        ),
    ) +
        rows(
            SETTINGS_GOOGLE_ROUTE,
            googleTitle,
            R.string.google_section to null,
            R.string.google_sign_in to R.string.search_words_google_sign_in,
            R.string.google_open_page to null,
            R.string.google_cancel to null,
            R.string.google_disconnect to R.string.search_words_google_disconnect,
            R.string.google_disconnect_title to null,
        )

/**
 * The MCP server list, its two add sheets, and the fixed rows of a server's detail screen. The
 * list has no entry of its own: App lists "MCP servers" already. The detail rows open the list,
 * because a server's detail route needs a server id.
 */
private val mcpEntries: List<SettingsEntry> =
    rows(
        SETTINGS_MCP_ROUTE,
        mcpTitle,
        R.string.mcp_add_server to null,
        R.string.mcp_add_stdio_server to null,
        R.string.mcp_add_title to R.string.search_words_mcp_add,
        R.string.mcp_add_name_label to null,
        R.string.mcp_add_url_label to null,
        R.string.mcp_add_headers_title to null,
        R.string.mcp_add_header_add to null,
        R.string.mcp_add_header_name_label to null,
        R.string.mcp_add_header_value_label to R.string.search_words_mcp_header_value,
        R.string.mcp_add_reveal to null,
        R.string.mcp_add_paste to null,
        R.string.mcp_add_done to null,
        R.string.mcp_stdio_add_title to R.string.search_words_mcp_stdio,
        R.string.mcp_stdio_command_label to R.string.search_words_mcp_command,
        R.string.mcp_stdio_arguments_label to null,
        R.string.mcp_stdio_environment_title to R.string.search_words_mcp_env,
        R.string.mcp_stdio_environment_add to null,
        R.string.mcp_stdio_environment_name_label to null,
        R.string.mcp_stdio_environment_value_label to null,
        R.string.mcp_stdio_confirmation_title to null,
        R.string.mcp_stdio_run to null,
        R.string.mcp_stdio_cancel to null,
        R.string.mcp_detail_tools_title to R.string.search_words_mcp_tools,
        R.string.mcp_test to R.string.search_words_mcp_test,
        R.string.mcp_refresh_tools to null,
        R.string.mcp_remove_server to R.string.search_words_mcp_remove,
        R.string.mcp_remove_keep to null,
    )

/** The "Agent changes" switches on the Skills and memory screen. Its own entry is in App. */
private val knowledgeEntries: List<SettingsEntry> =
    rows(
        SKILLS_MEMORY_ROUTE,
        skillsMemoryTitle,
        R.string.knowledge_section_title to R.string.search_words_knowledge,
        R.string.knowledge_skills to null,
        R.string.knowledge_memory to null,
        R.string.knowledge_vault to null,
    )

private val skillsEntries: List<SettingsEntry> =
    listOf(
        entry(skillsTitle, SKILLS_ROUTE, skillsMemoryTitle, R.string.search_words_skills_screen),
    ) +
        rows(
            SKILLS_ROUTE,
            skillsTitle,
            R.string.skills_install to null,
            R.string.skills_install_title to null,
            R.string.skills_install_url_label to R.string.search_words_skills_url,
            R.string.skills_install_preview to null,
            R.string.skills_install_pick_zip to R.string.search_words_skills_zip,
            R.string.skills_install_cancel to null,
        )

private val sampleSkillsEntries: List<SettingsEntry> =
    listOf(
        entry(
            R.string.skill_samples_title,
            SKILL_INSTALL_ROUTE,
            skillsTitle,
            R.string.search_words_sample_skills,
        ),
    ) +
        rows(
            SKILL_INSTALL_ROUTE,
            R.string.skill_samples_title,
            R.string.skill_samples_sources to R.string.search_words_sources,
            R.string.skill_samples_install to null,
        )

private val memoryEntries: List<SettingsEntry> =
    listOf(
        entry(memoryTitle, MEMORY_ROUTE, skillsMemoryTitle, R.string.search_words_memory_screen),
    ) +
        rows(
            MEMORY_ROUTE,
            memoryTitle,
            R.string.memory_file_memory to null,
            R.string.memory_file_user to null,
            R.string.memory_draft_label to null,
            R.string.memory_draft_add to R.string.search_words_memory_draft_add,
            R.string.memory_edit_label to null,
            R.string.memory_entry_save to null,
            R.string.memory_entry_cancel to null,
            R.string.memory_entry_edit to null,
            R.string.memory_entry_remove to null,
        )

/** The Vault list. Its "New note" button opens the New note screen, which has its own entry. */
private val vaultEntries: List<SettingsEntry> =
    listOf(
        entry(vaultTitle, VAULT_ROUTE, skillsMemoryTitle, R.string.search_words_vault),
    ) +
        rows(
            VAULT_ROUTE,
            vaultTitle,
            R.string.vault_sync to null,
        )

private val vaultNewEntries: List<SettingsEntry> =
    listOf(
        entry(vaultNewTitle, VAULT_NEW_ROUTE, vaultTitle, R.string.search_words_vault_new),
    ) +
        rows(
            VAULT_NEW_ROUTE,
            vaultNewTitle,
            R.string.vault_path_label to R.string.search_words_vault_path,
            R.string.vault_mode_replace to null,
            R.string.vault_mode_append to null,
            R.string.vault_source_label to null,
            R.string.vault_append_label to null,
            R.string.vault_save to null,
        )

private val vaultSyncEntries: List<SettingsEntry> =
    listOf(
        entry(vaultSyncTitle, VAULT_SYNC_ROUTE, vaultTitle, R.string.search_words_vault_sync),
    ) +
        rows(
            VAULT_SYNC_ROUTE,
            vaultSyncTitle,
            R.string.vault_sync_export_title to null,
            R.string.vault_sync_export_button to null,
            R.string.vault_sync_import_title to null,
            R.string.vault_sync_import_button to null,
            R.string.vault_sync_folder_title to null,
            R.string.vault_sync_folder_choose to R.string.search_words_vault_sync_folder,
            R.string.vault_sync_folder_sync to null,
            R.string.vault_sync_folder_stop to null,
        )

/** The lint screen has no fixed rows: its section headings include counts. */
private val vaultLintEntries: List<SettingsEntry> =
    listOf(
        entry(
            R.string.vault_lint_title,
            VAULT_LINT_ROUTE,
            vaultTitle,
            R.string.search_words_vault_lint,
        ),
    )

/**
 * The map screen needs a note path, so it has no route of its own here. Its entry opens the
 * Vault list, where the map is reached from a note.
 */
private val vaultMapEntries: List<SettingsEntry> =
    listOf(
        entry(R.string.vault_map_title, VAULT_ROUTE, vaultTitle, R.string.search_words_vault_map),
    )

/**
 * The Settings entries of the Connect part: the Connectors list and its chat and Google screens,
 * the MCP server list and its sheets, and the Skills, Memory and Vault screens. Declared last,
 * because the lists above must be initialized first.
 */
val settingsEntriesConnect: List<SettingsEntry> =
    listOf(
        connectorsHubEntries,
        telegramEntries,
        discordEntries,
        googleEntries,
        mcpEntries,
        knowledgeEntries,
        skillsEntries,
        sampleSkillsEntries,
        memoryEntries,
        vaultEntries,
        vaultNewEntries,
        vaultSyncEntries,
        vaultLintEntries,
        vaultMapEntries,
    ).flatten()
