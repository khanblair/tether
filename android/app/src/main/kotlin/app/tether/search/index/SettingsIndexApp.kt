package app.tether.search.index

import app.tether.R
import app.tether.nav.AGENT_READINESS_ROUTE
import app.tether.nav.Route
import app.tether.nav.SETTINGS_APPEARANCE_ROUTE
import app.tether.nav.SETTINGS_BATTERY_ROUTE
import app.tether.nav.SETTINGS_BUDGETS_ROUTE
import app.tether.nav.SETTINGS_CONNECTORS_ROUTE
import app.tether.nav.SETTINGS_DATA_ROUTE
import app.tether.nav.SETTINGS_DRAWER_ROUTE
import app.tether.nav.SETTINGS_EXECUTORS_ROUTE
import app.tether.nav.SETTINGS_GITHUB_ROUTE
import app.tether.nav.SETTINGS_MCP_ROUTE
import app.tether.nav.SETTINGS_MODELS_ROUTE
import app.tether.nav.SETTINGS_NOTIFICATIONS_ROUTE
import app.tether.nav.SETTINGS_PERMISSIONS_ROUTE
import app.tether.nav.SETTINGS_PRIVACY_ROUTE
import app.tether.nav.SETTINGS_PROFILE_ROUTE
import app.tether.nav.SETTINGS_QUALITY_ROUTE
import app.tether.nav.SETTINGS_WORKSPACE_ROUTE
import app.tether.nav.SKILLS_MEMORY_ROUTE
import app.tether.search.SettingsEntry

/** The provider detail route for Anthropic. Each provider detail screen has the same fixed rows. */
private const val PROVIDER_DETAIL_ROUTE = "providers/ANTHROPIC"

/** One row of a screen: its title, and extra words for search, or null. */
private fun link(
    title: Int,
    route: String,
    parent: Int,
    words: Int? = null,
): SettingsEntry = SettingsEntry(title = title, route = route, section = parent, words = words)

/** Rows of one screen. Each row's section is the screen's own title. */
private fun rows(
    route: String,
    section: Int,
    vararg items: Pair<Int, Int?>,
): List<SettingsEntry> = items.map { (title, words) -> link(title, route, section, words) }

/** A whole screen: its own entry under [parent], then its rows. */
private fun page(
    route: String,
    parent: Int,
    title: Pair<Int, Int?>,
    vararg items: Pair<Int, Int?>,
): List<SettingsEntry> {
    val (screen, words) = title
    return listOf(link(screen, route, parent, words)) + rows(route, screen, *items)
}

private val homeEntries: List<SettingsEntry> =
    listOf(
        link(
            R.string.route_settings_title,
            Route.Settings.path,
            R.string.route_settings_title,
        ),
        link(
            R.string.providers_title,
            Route.Providers.path,
            R.string.settings_section_models,
            R.string.search_words_providers,
        ),
        link(
            R.string.settings_area_list_models,
            SETTINGS_MODELS_ROUTE,
            R.string.settings_section_models,
            R.string.search_words_models_home,
        ),
        link(
            R.string.settings_area_list_permissions,
            SETTINGS_PERMISSIONS_ROUTE,
            R.string.settings_section_models,
            R.string.search_words_permissions_home,
        ),
        link(
            R.string.settings_area_list_budgets,
            SETTINGS_BUDGETS_ROUTE,
            R.string.settings_section_models,
            R.string.search_words_budgets,
        ),
        link(
            R.string.settings_area_list_skills,
            SKILLS_MEMORY_ROUTE,
            R.string.settings_section_tools,
            R.string.search_words_skills,
        ),
        link(
            R.string.settings_area_list_mcp,
            SETTINGS_MCP_ROUTE,
            R.string.settings_section_tools,
            R.string.search_words_mcp,
        ),
        link(
            R.string.settings_area_list_executors,
            SETTINGS_EXECUTORS_ROUTE,
            R.string.settings_section_tools,
        ),
        link(
            R.string.settings_area_list_readiness,
            AGENT_READINESS_ROUTE,
            R.string.settings_section_tools,
        ),
        link(
            R.string.settings_area_list_quality,
            SETTINGS_QUALITY_ROUTE,
            R.string.settings_section_tools,
            R.string.search_words_quality,
        ),
        link(
            R.string.settings_area_list_github,
            SETTINGS_GITHUB_ROUTE,
            R.string.settings_section_tools,
        ),
        link(
            R.string.settings_area_list_connectors,
            SETTINGS_CONNECTORS_ROUTE,
            R.string.settings_section_connections,
            R.string.search_words_connectors,
        ),
        link(
            R.string.appearance_title,
            SETTINGS_APPEARANCE_ROUTE,
            R.string.settings_section_app,
            R.string.search_words_appearance,
        ),
        link(
            R.string.settings_area_list_notifications,
            SETTINGS_NOTIFICATIONS_ROUTE,
            R.string.settings_section_app,
        ),
        link(
            R.string.settings_area_list_battery,
            SETTINGS_BATTERY_ROUTE,
            R.string.settings_section_app,
            R.string.search_words_battery,
        ),
        link(
            R.string.drawer_edit,
            SETTINGS_DRAWER_ROUTE,
            R.string.settings_section_app,
            R.string.search_words_drawer,
        ),
        link(
            R.string.settings_area_list_privacy,
            SETTINGS_PRIVACY_ROUTE,
            R.string.settings_section_privacy,
            R.string.search_words_privacy,
        ),
        link(
            R.string.settings_area_list_data,
            SETTINGS_DATA_ROUTE,
            R.string.settings_section_privacy,
            R.string.search_words_storage,
        ),
        link(
            R.string.settings_about_title,
            Route.About.path,
            R.string.route_settings_title,
            R.string.search_words_about,
        ),
    )

private val profileEntries: List<SettingsEntry> =
    page(
        SETTINGS_PROFILE_ROUTE,
        R.string.route_settings_title,
        R.string.settings_area_profile_title to null,
        R.string.settings_area_profile_name to R.string.search_words_profile_name,
    )

private val appearanceEntries: List<SettingsEntry> =
    page(
        SETTINGS_APPEARANCE_ROUTE,
        R.string.settings_section_app,
        R.string.appearance_title to R.string.search_words_appearance,
        R.string.appearance_theme to null,
        R.string.appearance_theme_system to null,
        R.string.appearance_theme_light to null,
        R.string.appearance_theme_dark to null,
        R.string.appearance_interface_size to null,
        R.string.appearance_text_size to R.string.search_words_text_size,
        R.string.appearance_follow_system to null,
        R.string.appearance_accent_color to R.string.search_words_accent,
        R.string.appearance_custom to null,
        R.string.appearance_plum to null,
        R.string.appearance_blue to null,
        R.string.appearance_green to null,
        R.string.appearance_yellow to null,
        R.string.appearance_red to null,
        R.string.appearance_hue to null,
        R.string.appearance_saturation to null,
        R.string.appearance_hex to null,
        R.string.appearance_preview to null,
        R.string.appearance_reset_plum to null,
        R.string.appearance_reset_all to null,
    )

private val notificationEntries: List<SettingsEntry> =
    page(
        SETTINGS_NOTIFICATIONS_ROUTE,
        R.string.settings_section_app,
        R.string.settings_area_notifications_title to null,
        R.string.settings_area_channels to null,
        R.string.settings_area_allow_notifications to R.string.search_words_allow_notifications,
        R.string.settings_area_open_system_settings to null,
        R.string.settings_area_notice_results_section to null,
        R.string.settings_area_notice_results to R.string.search_words_notice_results,
    )

private val permissionEntries: List<SettingsEntry> =
    page(
        SETTINGS_PERMISSIONS_ROUTE,
        R.string.settings_section_models,
        R.string.settings_area_permissions_title to null,
        R.string.settings_area_permissions_defaults to null,
        R.string.settings_area_default_mode to R.string.search_words_default_mode,
        R.string.settings_area_saved_rules to null,
        R.string.settings_area_push_guard to null,
        R.string.settings_area_models_per_project to null,
        R.string.session_mode_title to null,
        R.string.status_mode_plan to null,
        R.string.status_mode_ask to null,
        R.string.status_mode_accept_edits to null,
        R.string.status_mode_auto to null,
        R.string.settings_area_uses_app_default to null,
    )

private val privacyEntries: List<SettingsEntry> =
    page(
        SETTINGS_PRIVACY_ROUTE,
        R.string.settings_section_privacy,
        R.string.settings_area_privacy_title to null,
        R.string.settings_area_privacy_lock to null,
        R.string.settings_area_app_lock to R.string.search_words_app_lock,
        R.string.settings_area_privacy_screen_capture_section to null,
        R.string.settings_area_privacy_screen_capture to R.string.search_words_screen_capture,
        R.string.settings_area_privacy_protects to null,
    )

private val batteryEntries: List<SettingsEntry> =
    page(
        SETTINGS_BATTERY_ROUTE,
        R.string.settings_section_app,
        R.string.battery_title to null,
        R.string.battery_open_settings to null,
    )

private val drawerEntries: List<SettingsEntry> =
    page(
        SETTINGS_DRAWER_ROUTE,
        R.string.settings_section_app,
        R.string.drawer_edit to null,
        R.string.drawer_projects to null,
        R.string.drawer_attention to null,
        R.string.drawer_usage to R.string.search_words_drawer_usage,
        R.string.drawer_runs to null,
        R.string.drawer_artifacts to null,
        R.string.drawer_schedules to R.string.search_words_schedules,
        R.string.drawer_skills to null,
        R.string.drawer_sessions to R.string.search_words_drawer_sessions,
        R.string.drawer_restore_defaults to null,
    )

private val workspaceEntries: List<SettingsEntry> =
    page(
        SETTINGS_WORKSPACE_ROUTE,
        R.string.settings_section_privacy,
        R.string.workspace_title to R.string.search_words_workspace,
        R.string.workspace_current_folder to null,
        R.string.workspace_private_choice to null,
        R.string.workspace_custom_choice to null,
        R.string.workspace_path_label to null,
        R.string.workspace_use_private to null,
        R.string.workspace_allow_access to R.string.search_words_allow_access,
        R.string.workspace_save to null,
        R.string.workspace_data_projects to null,
        R.string.workspace_data_database to R.string.search_words_database,
        R.string.workspace_data_secrets to R.string.search_words_secrets,
        R.string.workspace_data_checkpoints to null,
        R.string.workspace_data_memory to null,
        R.string.workspace_data_skills to null,
        R.string.workspace_data_vault to null,
        R.string.workspace_data_crash_report to null,
    )

private val modelEntries: List<SettingsEntry> =
    page(
        SETTINGS_MODELS_ROUTE,
        R.string.settings_section_models,
        R.string.settings_area_models_title to null,
        R.string.settings_area_models_defaults to null,
        R.string.settings_area_default_model to R.string.search_words_models_home,
        R.string.settings_area_thinking_effort to R.string.search_words_effort,
        R.string.settings_review_model to R.string.search_words_review_model,
        R.string.settings_area_summary_model to null,
        R.string.settings_area_models_per_project to null,
        R.string.settings_area_open_providers to null,
        R.string.settings_area_effort_model_default to null,
        R.string.session_effort_low to null,
        R.string.session_effort_medium to null,
        R.string.session_effort_high to null,
        R.string.settings_area_uses_app_default to null,
    )

private val budgetEntries: List<SettingsEntry> =
    page(
        SETTINGS_BUDGETS_ROUTE,
        R.string.settings_section_models,
        R.string.budgets_title to null,
        R.string.budgets_daily_label to R.string.search_words_daily_limit,
        R.string.budgets_session_label to null,
        R.string.budgets_save to null,
        R.string.budgets_remove_limit to null,
    ) +
        page(
            Route.Cost.path,
            R.string.budgets_title,
            R.string.budgets_cost_title to R.string.search_words_cost,
            R.string.budgets_range_week to null,
            R.string.budgets_range_month to null,
            R.string.budgets_stat_today to null,
            R.string.budgets_stat_week to null,
            R.string.budgets_stat_month to null,
            R.string.budgets_chart_title_spend to null,
            R.string.budgets_chart_title_tokens to null,
            R.string.budgets_by_project to null,
            R.string.budgets_by_model to null,
        )

private val providerEntries: List<SettingsEntry> =
    page(
        Route.Providers.path,
        R.string.settings_section_models,
        R.string.providers_title to null,
    ) +
        rows(
            PROVIDER_DETAIL_ROUTE,
            R.string.providers_title,
            R.string.provider_detail_key_label to R.string.search_words_api_key,
            R.string.provider_detail_save to null,
            R.string.provider_detail_test to R.string.search_words_test,
            R.string.provider_detail_remove to null,
        )

/**
 * The Settings entries of the App part: the Settings home page, then the screens and rows of
 * Profile, Appearance, Notifications, Permissions, Privacy, Battery, Drawer, Workspace, Models,
 * Budgets and Cost, and the provider screens (fixed rows only). Declared last, because the lists
 * above must be initialized first.
 */
val settingsEntriesApp: List<SettingsEntry> =
    listOf(
        homeEntries,
        profileEntries,
        appearanceEntries,
        notificationEntries,
        permissionEntries,
        privacyEntries,
        batteryEntries,
        drawerEntries,
        workspaceEntries,
        modelEntries,
        budgetEntries,
        providerEntries,
    ).flatten()
