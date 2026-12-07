package app.tether.search.index

import app.tether.R
import app.tether.nav.AGENT_READINESS_ROUTE
import app.tether.nav.HELP_ROUTE
import app.tether.nav.Route
import app.tether.search.SettingsEntry

/** Rows of one screen. Each row's section is [section], the screen's own title. */
private fun moreRows(
    route: String,
    section: Int,
    vararg items: Pair<Int, Int?>,
): List<SettingsEntry> = items.map { (title, words) -> SettingsEntry(title, route, section, words) }

/** A whole screen: its own entry under [parent], then its rows. */
private fun morePage(
    route: String,
    parent: Int,
    title: Pair<Int, Int?>,
    vararg items: Pair<Int, Int?>,
): List<SettingsEntry> {
    val (screen, words) = title
    return listOf(SettingsEntry(screen, route, parent, words)) + moreRows(route, screen, *items)
}

/** The About screen and its update card. Its last row replays the first-run welcome. */
private val aboutEntries: List<SettingsEntry> =
    morePage(
        Route.About.path,
        R.string.route_settings_title,
        R.string.about_title to R.string.search_words_about,
        R.string.updates_idle_title to R.string.search_words_updates,
        R.string.updates_check_action to null,
        R.string.updates_download_action to null,
        R.string.updates_install_action to null,
        R.string.updates_store_action to null,
        R.string.updates_play_title to null,
        R.string.about_show_welcome_title to R.string.search_words_show_welcome,
    )

/** The Help screen (`/help`): its title and the four fixed group headings. */
private val helpEntries: List<SettingsEntry> =
    morePage(
        HELP_ROUTE,
        R.string.route_session_title,
        R.string.context_help_help_title to R.string.search_words_help_commands,
        R.string.context_help_group_session to null,
        R.string.context_help_group_project to null,
        R.string.context_help_group_tools to null,
        R.string.context_help_group_skills to null,
    )

/**
 * The Agent readiness rows. Its screen title is already a row of the App part (the home page
 * link), so only the section headings and the fixed labels are listed here.
 */
private val readinessEntries: List<SettingsEntry> =
    moreRows(
        AGENT_READINESS_ROUTE,
        R.string.readiness_title,
        R.string.readiness_section_run to null,
        R.string.readiness_section_network to null,
        R.string.readiness_section_git to null,
        R.string.readiness_section_knowledge to null,
        R.string.readiness_section_control to null,
        R.string.readiness_linux to R.string.search_words_linux,
        R.string.readiness_sandbox_packs to null,
        R.string.readiness_ci to null,
        R.string.readiness_network_access to R.string.search_words_network,
        R.string.readiness_repository to R.string.search_words_repo_branch,
        R.string.readiness_remote to null,
        R.string.readiness_github to R.string.search_words_github,
        R.string.readiness_identity to R.string.search_words_identity,
        R.string.readiness_skills to null,
        R.string.readiness_memory to null,
        R.string.readiness_vault to null,
        R.string.readiness_mode to R.string.search_words_permission_mode,
    )

/** The Linux shell screen. It has no fixed rows of its own, only its title. */
private val linuxEntries: List<SettingsEntry> =
    morePage(
        Route.Linux.path,
        R.string.executors_title,
        R.string.linux_title to R.string.search_words_shell,
    )

/** The Scheduled tasks library: its tabs, sort and filter labels, and its sheets' fixed labels. */
private val scheduleEntries: List<SettingsEntry> =
    morePage(
        Route.Schedules.path,
        R.string.settings_section_app,
        R.string.schedules_title to R.string.search_words_schedules,
        R.string.schedules_new to null,
        R.string.schedules_sort to null,
        R.string.schedules_sort_next to null,
        R.string.schedules_sort_recent to null,
        R.string.schedules_sort_title to null,
        R.string.schedules_yours to null,
        R.string.schedules_templates to null,
        R.string.schedules_search to null,
        R.string.schedules_filter_all to null,
        R.string.schedules_filter_enabled to null,
        R.string.schedules_filter_attention to R.string.search_words_schedule_filter,
        R.string.schedules_filter_disabled to R.string.search_words_schedule_off,
        R.string.schedules_template_preview to null,
        R.string.schedules_create_draft to null,
    )

/** The first-run welcome, which About can replay. Its fixed step and field labels. */
private val onboardingEntries: List<SettingsEntry> =
    morePage(
        Route.Onboarding.path,
        R.string.about_title,
        R.string.route_onboarding_title to R.string.search_words_onboarding,
        R.string.onboarding_name_label to null,
        R.string.onboarding_key_title to null,
        R.string.onboarding_key_label to null,
        R.string.onboarding_save_and_test to null,
        R.string.onboarding_project_title to null,
        R.string.onboarding_new_project to null,
        R.string.onboarding_clone_title to null,
        R.string.onboarding_import_title to null,
        R.string.onboarding_skip to null,
    )

/**
 * The Settings entries of the More part: About and its update card, Help (`/help`), the Agent
 * readiness rows, the Linux shell, the Scheduled tasks library, and the first-run welcome. Declared
 * last, because the lists above must be initialized first.
 */
val settingsEntriesMore: List<SettingsEntry> =
    listOf(
        aboutEntries,
        helpEntries,
        readinessEntries,
        linuxEntries,
        scheduleEntries,
        onboardingEntries,
    ).flatten()
