package app.tether.search.index

import app.tether.R
import app.tether.nav.Route
import app.tether.nav.SETTINGS_BACKUP_ROUTE
import app.tether.nav.SETTINGS_CI_RUNS_ROUTE
import app.tether.nav.SETTINGS_DATA_ROUTE
import app.tether.nav.SETTINGS_EXECUTORS_ROUTE
import app.tether.nav.SETTINGS_GITHUB_ROUTE
import app.tether.nav.SETTINGS_GIT_IDENTITY_ROUTE
import app.tether.nav.SETTINGS_QUALITY_ROUTE
import app.tether.nav.SETTINGS_STORAGE_HISTORY_ROUTE
import app.tether.nav.SETTINGS_STORAGE_LINUX_ROUTE
import app.tether.nav.SETTINGS_STORAGE_PACKS_ROUTE
import app.tether.nav.SETTINGS_STORAGE_PROJECTS_ROUTE
import app.tether.nav.SETTINGS_STORAGE_REWIND_ROUTE
import app.tether.search.SettingsEntry

// Section aliases, so each entry below fits on one line.
private val privacyHeading = R.string.settings_section_privacy
private val toolsHeading = R.string.settings_section_tools
private val storageTitle = R.string.settings_area_data_title
private val backupTitle = R.string.backup_title
private val historyTitle = R.string.storage_retention_history_title
private val rewindTitle = R.string.storage_retention_rewind_title
private val linuxTitle = R.string.storage_machine_linux_title
private val packsTitle = R.string.storage_machine_packs_title
private val projectsTitle = R.string.storage_projects_title
private val executorsTitle = R.string.executors_title
private val ciRunsTitle = R.string.executors_runs_title
private val githubTitle = R.string.github_account_title
private val identityTitle = R.string.github_identity_title
private val cloneTitle = R.string.github_clone_title
private val qualityTitle = R.string.quality_title

// Extra-word aliases for the entries below.
private val wordsDataStorage = R.string.search_words_data_storage
private val wordsLogs = R.string.search_words_logs
private val wordsAppSize = R.string.search_words_app_size
private val wordsAppCache = R.string.search_words_app_cache
private val wordsAppInfo = R.string.search_words_app_info
private val wordsUpdates = R.string.search_words_updates
private val wordsCrash = R.string.search_words_crash
private val wordsClearCaches = R.string.search_words_clear_caches
private val wordsCheckpoints = R.string.search_words_checkpoints
private val wordsKeys = R.string.search_words_keys
private val wordsDataDatabase = R.string.search_words_data_database
private val wordsDataSecrets = R.string.search_words_data_secrets
private val wordsRefresh = R.string.search_words_refresh
private val wordsRam = R.string.search_words_ram
private val wordsCpu = R.string.search_words_cpu
private val wordsThreads = R.string.search_words_threads
private val wordsReset = R.string.search_words_reset
private val wordsBackup = R.string.search_words_backup
private val wordsChatHistory = R.string.search_words_chat_history
private val wordsPassphrase = R.string.search_words_passphrase
private val wordsBackupCreate = R.string.search_words_backup_create
private val wordsRestorePick = R.string.search_words_restore_pick
private val wordsRestoreButton = R.string.search_words_restore_button
private val wordsHistory = R.string.search_words_history
private val wordsDeleteOld = R.string.search_words_delete_old
private val wordsRewind = R.string.search_words_rewind
private val wordsUnused = R.string.search_words_unused
private val wordsLinux = R.string.search_words_linux
private val wordsPacks = R.string.search_words_packs
private val wordsPrune = R.string.search_words_prune
private val wordsProjects = R.string.search_words_projects
private val wordsProjectDelete = R.string.search_words_project_delete
private val wordsProjectRemove = R.string.search_words_project_remove
private val wordsRestoreFile = R.string.search_words_restore_file
private val wordsArchive = R.string.search_words_archive
private val wordsIgnored = R.string.search_words_ignored
private val wordsExecutors = R.string.search_words_executors
private val wordsInstall = R.string.search_words_install
private val wordsLinuxBackground = R.string.search_words_linux_background
private val wordsRepair = R.string.search_words_repair
private val wordsShell = R.string.search_words_shell
private val wordsCi = R.string.search_words_ci
private val wordsNetwork = R.string.search_words_network
private val wordsWorkflow = R.string.search_words_workflow
private val wordsGithub = R.string.search_words_github
private val wordsSignIn = R.string.search_words_sign_in
private val wordsSignOut = R.string.search_words_sign_out
private val wordsToken = R.string.search_words_token
private val wordsIdentity = R.string.search_words_identity
private val wordsClone = R.string.search_words_clone
private val wordsCloneUrl = R.string.search_words_clone_url
private val wordsCloneHistory = R.string.search_words_clone_history
private val wordsDownload = R.string.search_words_download
private val wordsQualityGate = R.string.search_words_quality_gate
private val wordsNewProject = R.string.search_words_new_project
private val wordsLimit = R.string.search_words_limit
private val wordsResetDefault = R.string.search_words_reset_default

/** One settings row for the search index. [words] is an optional extra-words string. */
private fun entry(
    title: Int,
    route: String,
    section: Int,
    words: Int? = null,
) = SettingsEntry(title = title, route = route, section = section, words = words)

private fun dataRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_DATA_ROUTE, section, words)

private fun backupRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_BACKUP_ROUTE, section, words)

private fun historyRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_STORAGE_HISTORY_ROUTE, section, words)

private fun rewindRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_STORAGE_REWIND_ROUTE, section, words)

private fun linuxRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_STORAGE_LINUX_ROUTE, section, words)

private fun packsRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_STORAGE_PACKS_ROUTE, section, words)

private fun projectsRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_STORAGE_PROJECTS_ROUTE, section, words)

private fun executorsRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_EXECUTORS_ROUTE, section, words)

private fun ciRunsRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_CI_RUNS_ROUTE, section, words)

private fun githubRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_GITHUB_ROUTE, section, words)

private fun identityRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_GIT_IDENTITY_ROUTE, section, words)

private fun cloneRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, Route.CloneProject.path, section, words)

private fun qualityRow(
    title: Int,
    section: Int,
    words: Int? = null,
) = entry(title, SETTINGS_QUALITY_ROUTE, section, words)

private val dataEntries: List<SettingsEntry> =
    listOf(
        dataRow(R.string.settings_area_data_title, privacyHeading, wordsDataStorage),
        dataRow(R.string.logs_section_title, storageTitle),
        dataRow(R.string.logs_export_title, storageTitle, wordsLogs),
        dataRow(R.string.storage_section_app, storageTitle),
        dataRow(R.string.storage_app_size, storageTitle, wordsAppSize),
        dataRow(R.string.storage_app_data, storageTitle),
        dataRow(R.string.storage_app_cache, storageTitle, wordsAppCache),
        dataRow(R.string.storage_open_app_info, storageTitle, wordsAppInfo),
        dataRow(R.string.storage_check_updates, storageTitle, wordsUpdates),
        dataRow(R.string.storage_section_work, storageTitle),
        dataRow(R.string.storage_category_memory, storageTitle),
        dataRow(R.string.storage_section_rebuild, storageTitle),
        dataRow(R.string.storage_category_crash, storageTitle, wordsCrash),
        dataRow(R.string.storage_clear_caches, storageTitle, wordsClearCaches),
        dataRow(R.string.storage_clear_caches_title, storageTitle),
        dataRow(R.string.storage_section_rewind, storageTitle),
        dataRow(R.string.storage_category_rewind, storageTitle, wordsCheckpoints),
        dataRow(R.string.storage_section_private, storageTitle),
        dataRow(R.string.storage_category_keys, storageTitle, wordsKeys),
        dataRow(R.string.workspace_data_title, storageTitle),
        dataRow(R.string.workspace_data_database, storageTitle, wordsDataDatabase),
        dataRow(R.string.workspace_data_secrets, storageTitle, wordsDataSecrets),
        dataRow(R.string.workspace_data_memory, storageTitle),
        dataRow(R.string.workspace_data_skills, storageTitle),
        dataRow(R.string.workspace_data_vault, storageTitle),
        dataRow(R.string.resource_section_title, storageTitle),
        dataRow(R.string.resource_refresh, storageTitle, wordsRefresh),
        dataRow(R.string.resource_memory_now, storageTitle, wordsRam),
        dataRow(R.string.resource_memory_peak, storageTitle),
        dataRow(R.string.resource_cpu_use, storageTitle, wordsCpu),
        dataRow(R.string.resource_cpu_time, storageTitle),
        dataRow(R.string.resource_threads, storageTitle, wordsThreads),
        dataRow(R.string.resource_data_folder, storageTitle),
        dataRow(R.string.resource_cache_folder, storageTitle),
        dataRow(R.string.storage_reset_section_title, storageTitle),
        dataRow(R.string.storage_reset_row_title, storageTitle, wordsReset),
        dataRow(R.string.storage_reset_sheet_title, storageTitle),
        dataRow(R.string.storage_reset_confirm, storageTitle),
    )

private val backupEntries: List<SettingsEntry> =
    listOf(
        backupRow(R.string.backup_title, storageTitle, wordsBackup),
        backupRow(R.string.backup_create_title, backupTitle),
        backupRow(R.string.backup_include_history, backupTitle, wordsChatHistory),
        backupRow(R.string.backup_projects_title, backupTitle),
        backupRow(R.string.backup_projects_all, backupTitle),
        backupRow(R.string.backup_passphrase_switch, backupTitle, wordsPassphrase),
        backupRow(R.string.backup_passphrase_field, backupTitle),
        backupRow(R.string.backup_passphrase_confirm_field, backupTitle),
        backupRow(R.string.backup_create_button, backupTitle, wordsBackupCreate),
        backupRow(R.string.backup_restore_title, backupTitle),
        backupRow(R.string.backup_restore_pick, backupTitle, wordsRestorePick),
        backupRow(R.string.backup_restore_sheet_title, backupTitle),
        backupRow(R.string.backup_passphrase_submit, backupTitle),
        backupRow(R.string.backup_restore_button, backupTitle, wordsRestoreButton),
        backupRow(R.string.backup_cancel_restore, backupTitle),
    )

private val storageSubEntries: List<SettingsEntry> =
    listOf(
        historyRow(R.string.storage_retention_history_title, storageTitle, wordsHistory),
        historyRow(R.string.storage_retention_keep_history_for, historyTitle),
        historyRow(R.string.storage_retention_space_by_project, historyTitle),
        historyRow(R.string.storage_retention_delete_old_title, historyTitle, wordsDeleteOld),
        rewindRow(R.string.storage_retention_rewind_title, storageTitle, wordsRewind),
        rewindRow(R.string.storage_retention_keep_rewind_for, rewindTitle),
        rewindRow(R.string.storage_retention_section_clean_up, rewindTitle),
        rewindRow(R.string.storage_retention_remove_unused, rewindTitle, wordsUnused),
        rewindRow(R.string.storage_retention_remove_older, rewindTitle),
        rewindRow(R.string.storage_retention_remove_older_title, rewindTitle),
        rewindRow(R.string.storage_retention_remove_older_confirm, rewindTitle),
        linuxRow(R.string.storage_machine_linux_title, storageTitle, wordsLinux),
        linuxRow(R.string.storage_machine_linux_parts_title, linuxTitle),
        linuxRow(R.string.storage_machine_part_root, linuxTitle),
        linuxRow(R.string.storage_machine_part_cache, linuxTitle),
        linuxRow(R.string.storage_machine_part_previous, linuxTitle),
        linuxRow(R.string.storage_machine_part_other, linuxTitle),
        linuxRow(R.string.storage_machine_action_download, linuxTitle),
        linuxRow(R.string.storage_machine_action_previous, linuxTitle),
        linuxRow(R.string.storage_machine_action_remove_all, linuxTitle),
        linuxRow(R.string.storage_machine_download_title, linuxTitle),
        linuxRow(R.string.storage_machine_previous_title, linuxTitle),
        linuxRow(R.string.storage_machine_remove_title, linuxTitle),
        packsRow(R.string.storage_machine_packs_title, storageTitle, wordsPacks),
        packsRow(R.string.storage_machine_prune, packsTitle, wordsPrune),
        packsRow(R.string.storage_machine_prune_title, packsTitle),
        packsRow(R.string.storage_machine_pack_remove_confirm, packsTitle),
        projectsRow(R.string.storage_projects_title, storageTitle, wordsProjects),
        projectsRow(R.string.storage_projects_action_delete, projectsTitle, wordsProjectDelete),
        projectsRow(R.string.storage_projects_action_remove, projectsTitle, wordsProjectRemove),
        projectsRow(R.string.storage_projects_action_delete_files, projectsTitle),
        projectsRow(R.string.restore_file_action, projectsTitle, wordsRestoreFile),
        projectsRow(R.string.archive_file_action, projectsTitle, wordsArchive),
        projectsRow(R.string.storage_projects_delete_files_confirm, projectsTitle),
        projectsRow(R.string.archive_file_include_ignored, projectsTitle, wordsIgnored),
        projectsRow(R.string.archive_file_choose, projectsTitle),
        projectsRow(R.string.archive_file_remove_title, projectsTitle),
        projectsRow(R.string.archive_file_remove_confirm, projectsTitle),
    )

private val executorsEntries: List<SettingsEntry> =
    listOf(
        executorsRow(R.string.executors_title, toolsHeading, wordsExecutors),
        executorsRow(R.string.executors_section_sandbox, executorsTitle),
        executorsRow(R.string.executors_install, executorsTitle, wordsInstall),
        executorsRow(R.string.executors_section_linux, executorsTitle),
        executorsRow(R.string.linux_background_title, executorsTitle, wordsLinuxBackground),
        executorsRow(R.string.linux_background_while_running_title, executorsTitle),
        executorsRow(R.string.linux_background_when_installed_title, executorsTitle),
        executorsRow(R.string.executors_linux_repair, executorsTitle, wordsRepair),
        executorsRow(R.string.linux_open_shell, executorsTitle, wordsShell),
        executorsRow(R.string.executors_linux_remove, executorsTitle),
        executorsRow(R.string.executors_section_ci, executorsTitle),
        executorsRow(R.string.executors_ci_view_runs, executorsTitle, wordsCi),
        executorsRow(R.string.executors_section_network, executorsTitle),
        executorsRow(R.string.executors_network_title, executorsTitle, wordsNetwork),
        ciRunsRow(R.string.executors_runs_title, executorsTitle, wordsCi),
        ciRunsRow(R.string.executors_workflow_proposal_title, ciRunsTitle, wordsWorkflow),
        ciRunsRow(R.string.executors_workflow_add, ciRunsTitle),
    )

private val githubEntries: List<SettingsEntry> =
    listOf(
        githubRow(R.string.github_account_title, toolsHeading, wordsGithub),
        githubRow(R.string.github_account_edit_identity, githubTitle),
        githubRow(R.string.github_account_sign_in, githubTitle, wordsSignIn),
        githubRow(R.string.github_device_title, githubTitle),
        githubRow(R.string.github_device_code_label, githubTitle),
        githubRow(R.string.github_device_copy, githubTitle),
        githubRow(R.string.github_device_open, githubTitle),
        githubRow(R.string.github_account_name, githubTitle),
        githubRow(R.string.github_account_email, githubTitle),
        githubRow(R.string.github_account_token_type, githubTitle),
        githubRow(R.string.github_account_repositories, githubTitle),
        githubRow(R.string.github_account_sign_out, githubTitle, wordsSignOut),
        githubRow(R.string.github_account_token_title, githubTitle),
        githubRow(R.string.github_account_token_label, githubTitle, wordsToken),
        githubRow(R.string.github_account_token_paste, githubTitle),
        githubRow(R.string.github_account_token_sign_in, githubTitle),
        githubRow(R.string.github_account_token_reveal, githubTitle),
        identityRow(R.string.github_identity_title, githubTitle, wordsIdentity),
        identityRow(R.string.github_identity_name_label, identityTitle),
        identityRow(R.string.github_identity_email_label, identityTitle),
        identityRow(R.string.github_identity_save, identityTitle),
        cloneRow(R.string.github_clone_title, githubTitle, wordsClone),
        cloneRow(R.string.github_clone_url_label, cloneTitle, wordsCloneUrl),
        cloneRow(R.string.github_clone_name_label, cloneTitle),
        cloneRow(R.string.github_clone_history_label, cloneTitle, wordsCloneHistory),
        cloneRow(R.string.github_clone_sign_in_button, cloneTitle),
        cloneRow(R.string.github_clone_button, cloneTitle, wordsDownload),
        cloneRow(R.string.github_clone_repos_title, cloneTitle),
        cloneRow(R.string.github_clone_load_more, cloneTitle),
    )

private val qualityEntries: List<SettingsEntry> =
    listOf(
        qualityRow(R.string.quality_title, toolsHeading, wordsQualityGate),
        qualityRow(R.string.quality_section_smell, qualityTitle),
        qualityRow(R.string.quality_section_slop, qualityTitle),
        qualityRow(R.string.quality_new_project, qualityTitle, wordsNewProject),
        qualityRow(R.string.quality_edit_limit_label, qualityTitle, wordsLimit),
        qualityRow(R.string.quality_edit_save, qualityTitle),
        qualityRow(R.string.quality_edit_reset, qualityTitle, wordsResetDefault),
        qualityRow(R.string.quality_rule_function_length_name, qualityTitle),
        qualityRow(R.string.quality_rule_nesting_depth_name, qualityTitle),
        qualityRow(R.string.quality_rule_parameter_count_name, qualityTitle),
        qualityRow(R.string.quality_rule_file_length_name, qualityTitle),
        qualityRow(R.string.quality_rule_large_type_name, qualityTitle),
        qualityRow(R.string.quality_rule_duplicate_block_name, qualityTitle),
        qualityRow(R.string.quality_rule_dead_code_name, qualityTitle),
        qualityRow(R.string.quality_rule_commented_out_code_name, qualityTitle),
        qualityRow(R.string.quality_rule_magic_number_name, qualityTitle),
        qualityRow(R.string.quality_rule_swallowed_error_name, qualityTitle),
        qualityRow(R.string.quality_rule_debug_print_name, qualityTitle),
        qualityRow(R.string.quality_rule_todo_without_issue_name, qualityTitle),
        qualityRow(R.string.quality_rule_restating_comment_name, qualityTitle),
        qualityRow(R.string.quality_rule_placeholder_body_name, qualityTitle),
        qualityRow(R.string.quality_rule_unknown_import_name, qualityTitle),
        qualityRow(R.string.quality_rule_broad_catch_name, qualityTitle),
        qualityRow(R.string.quality_rule_unused_added_function_name, qualityTitle),
        qualityRow(R.string.quality_rule_generic_name_name, qualityTitle),
        qualityRow(R.string.quality_rule_banned_word_identifier_name, qualityTitle),
        qualityRow(R.string.quality_rule_emoji_in_log_name, qualityTitle),
        qualityRow(R.string.quality_rule_test_constant_assertion_name, qualityTitle),
        qualityRow(R.string.quality_rule_test_without_assertion_name, qualityTitle),
        qualityRow(R.string.quality_rule_test_removed_or_skipped_name, qualityTitle),
        qualityRow(R.string.quality_rule_test_mocks_unit_under_test_name, qualityTitle),
        qualityRow(R.string.quality_rule_test_snapshot_without_change_name, qualityTitle),
    )

/** Settings entries for the Storage screens, Executors, GitHub, and Quality. */
val settingsEntriesData: List<SettingsEntry> =
    listOf(
        dataEntries,
        backupEntries,
        storageSubEntries,
        executorsEntries,
        githubEntries,
        qualityEntries,
    ).flatten()
