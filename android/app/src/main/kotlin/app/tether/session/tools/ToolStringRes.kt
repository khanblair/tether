package app.tether.session.tools

import app.tether.R

/** The string resource that names a status. Exhaustive, so a new label needs a string. */
internal fun ToolStatusLabel.labelRes(): Int =
    when (this) {
        ToolStatusLabel.Proposed -> R.string.tools_status_proposed
        ToolStatusLabel.Allowed -> R.string.tools_status_allowed
        ToolStatusLabel.NeedsApproval -> R.string.tools_status_needs_approval
        ToolStatusLabel.Running -> R.string.tools_status_running
        ToolStatusLabel.Done -> R.string.tools_status_done
        ToolStatusLabel.Failed -> R.string.tools_status_failed
        ToolStatusLabel.TimedOut -> R.string.tools_status_timed_out
        ToolStatusLabel.Denied -> R.string.tools_status_denied
        ToolStatusLabel.Blocked -> R.string.tools_status_blocked
        ToolStatusLabel.Cancelled -> R.string.tools_status_cancelled
    }

/** The three forms of a verb: imperative, present, and past. */
internal class VerbRes(
    val imperative: Int,
    val present: Int,
    val past: Int,
) {
    /** The string for [tense]. */
    fun forTense(tense: ToolTense): Int =
        when (tense) {
            ToolTense.Imperative -> imperative
            ToolTense.Present -> present
            ToolTense.Past -> past
        }
}

/**
 * The verb of a title, for kinds that take a target. Kinds with a fixed name (git, pull request,
 * CI logs) are not in the table and return null, so they use [fixedTitleRes] instead.
 */
internal fun verbRes(kind: ToolTitleKind): VerbRes? = VERB_TABLE[kind]

/** Verb forms by kind. [ToolTitleKind.Unknown] is the fallback for tools not listed here. */
private val VERB_TABLE: Map<ToolTitleKind, VerbRes> =
    mapOf(
        ToolTitleKind.ReadFile to
            VerbRes(
                R.string.tools_verb_read_imperative,
                R.string.tools_verb_read_present,
                R.string.tools_verb_read_past,
            ),
        ToolTitleKind.WriteFile to
            VerbRes(
                R.string.tools_verb_write_imperative,
                R.string.tools_verb_write_present,
                R.string.tools_verb_write_past,
            ),
        ToolTitleKind.EditFile to
            VerbRes(
                R.string.tools_verb_edit_imperative,
                R.string.tools_verb_edit_present,
                R.string.tools_verb_edit_past,
            ),
        ToolTitleKind.DeleteFile to
            VerbRes(
                R.string.tools_verb_delete_imperative,
                R.string.tools_verb_delete_present,
                R.string.tools_verb_delete_past,
            ),
        ToolTitleKind.ListDir to
            VerbRes(
                R.string.tools_verb_list_imperative,
                R.string.tools_verb_list_present,
                R.string.tools_verb_list_past,
            ),
        ToolTitleKind.Search to
            VerbRes(
                R.string.tools_verb_search_imperative,
                R.string.tools_verb_search_present,
                R.string.tools_verb_search_past,
            ),
        ToolTitleKind.Run to
            VerbRes(
                R.string.tools_verb_run_imperative,
                R.string.tools_verb_run_present,
                R.string.tools_verb_run_past,
            ),
        ToolTitleKind.RunServer to
            VerbRes(
                R.string.tools_server_run_imperative,
                R.string.tools_server_run_present,
                R.string.tools_server_run_past,
            ),
        ToolTitleKind.ProcessList to
            VerbRes(
                R.string.tools_process_list_imperative,
                R.string.tools_process_list_present,
                R.string.tools_process_list_past,
            ),
        ToolTitleKind.ProcessLogs to
            VerbRes(
                R.string.tools_process_logs_imperative,
                R.string.tools_process_logs_present,
                R.string.tools_process_logs_past,
            ),
        ToolTitleKind.ProcessStop to
            VerbRes(
                R.string.tools_process_stop_imperative,
                R.string.tools_process_stop_present,
                R.string.tools_process_stop_past,
            ),
        ToolTitleKind.Preview to
            VerbRes(
                R.string.tools_preview_imperative,
                R.string.tools_preview_present,
                R.string.tools_preview_past,
            ),
        ToolTitleKind.CiRun to
            VerbRes(
                R.string.tools_verb_ci_run_imperative,
                R.string.tools_verb_ci_run_present,
                R.string.tools_verb_ci_run_past,
            ),
        ToolTitleKind.GitInit to
            VerbRes(
                R.string.github_tool_git_init_imperative,
                R.string.github_tool_git_init_present,
                R.string.github_tool_git_init_past,
            ),
        ToolTitleKind.GithubRepoCreate to
            VerbRes(
                R.string.github_tool_repo_create_imperative,
                R.string.github_tool_repo_create_present,
                R.string.github_tool_repo_create_past,
            ),
        ToolTitleKind.GithubApi to
            VerbRes(
                R.string.github_tool_api_imperative,
                R.string.github_tool_api_present,
                R.string.github_tool_api_past,
            ),
        ToolTitleKind.ArtifactCreate to
            VerbRes(
                R.string.artifact_tool_create_imperative,
                R.string.artifact_tool_create_present,
                R.string.artifact_tool_create_past,
            ),
        ToolTitleKind.ArtifactUpdate to
            VerbRes(
                R.string.artifact_tool_update_imperative,
                R.string.artifact_tool_update_present,
                R.string.artifact_tool_update_past,
            ),
        ToolTitleKind.ArtifactRead to
            VerbRes(
                R.string.artifact_tool_read_imperative,
                R.string.artifact_tool_read_present,
                R.string.artifact_tool_read_past,
            ),
        ToolTitleKind.SkillsList to
            VerbRes(
                R.string.tools_verb_skills_list_imperative,
                R.string.tools_verb_skills_list_present,
                R.string.tools_verb_skills_list_past,
            ),
        ToolTitleKind.SkillView to
            VerbRes(
                R.string.tools_verb_skill_view_imperative,
                R.string.tools_verb_skill_view_present,
                R.string.tools_verb_skill_view_past,
            ),
        ToolTitleKind.SessionSearch to
            VerbRes(
                R.string.tools_verb_session_search_imperative,
                R.string.tools_verb_session_search_present,
                R.string.tools_verb_session_search_past,
            ),
        ToolTitleKind.VaultSearch to
            VerbRes(
                R.string.tools_verb_vault_search_imperative,
                R.string.tools_verb_vault_search_present,
                R.string.tools_verb_vault_search_past,
            ),
        ToolTitleKind.VaultRead to
            VerbRes(
                R.string.tools_verb_vault_read_imperative,
                R.string.tools_verb_vault_read_present,
                R.string.tools_verb_vault_read_past,
            ),
        ToolTitleKind.VaultMap to
            VerbRes(
                R.string.tools_verb_vault_map_imperative,
                R.string.tools_verb_vault_map_present,
                R.string.tools_verb_vault_map_past,
            ),
        ToolTitleKind.VaultLinks to
            VerbRes(
                R.string.tools_verb_vault_links_imperative,
                R.string.tools_verb_vault_links_present,
                R.string.tools_verb_vault_links_past,
            ),
        ToolTitleKind.VaultOrphans to
            VerbRes(
                R.string.tools_verb_vault_orphans_imperative,
                R.string.tools_verb_vault_orphans_present,
                R.string.tools_verb_vault_orphans_past,
            ),
        ToolTitleKind.VaultWrite to
            VerbRes(
                R.string.tools_verb_vault_write_imperative,
                R.string.tools_verb_vault_write_present,
                R.string.tools_verb_vault_write_past,
            ),
        ToolTitleKind.VaultAppend to
            VerbRes(
                R.string.tools_verb_vault_append_imperative,
                R.string.tools_verb_vault_append_present,
                R.string.tools_verb_vault_append_past,
            ),
        ToolTitleKind.WebFetch to
            VerbRes(
                R.string.tools_verb_web_fetch_imperative,
                R.string.tools_verb_web_fetch_present,
                R.string.tools_verb_web_fetch_past,
            ),
        ToolTitleKind.ToolResultRead to
            VerbRes(
                R.string.tools_verb_tool_result_read_imperative,
                R.string.tools_verb_tool_result_read_present,
                R.string.tools_verb_tool_result_read_past,
            ),
        ToolTitleKind.Explore to
            VerbRes(
                R.string.tools_verb_explore_imperative,
                R.string.tools_verb_explore_present,
                R.string.tools_verb_explore_past,
            ),
        ToolTitleKind.Unknown to
            VerbRes(
                R.string.tools_verb_unknown_imperative,
                R.string.tools_verb_unknown_present,
                R.string.tools_verb_unknown_past,
            ),
    )

/** The fixed title of a kind that has no verb, such as "Git status". Null for verb kinds. */
internal fun fixedTitleRes(kind: ToolTitleKind): Int? =
    when (kind) {
        ToolTitleKind.GitStatus -> R.string.tools_title_git_status
        ToolTitleKind.GitDiff -> R.string.tools_title_git_diff
        ToolTitleKind.GitLog -> R.string.tools_title_git_log
        ToolTitleKind.GitCommit -> R.string.tools_title_git_commit
        ToolTitleKind.GitPush -> R.string.tools_title_git_push
        ToolTitleKind.GitBranch -> R.string.tools_title_git_branch
        ToolTitleKind.PrCreate -> R.string.tools_title_pr_create
        ToolTitleKind.PrStatus -> R.string.tools_title_pr_status
        ToolTitleKind.CiLogs -> R.string.tools_title_ci_logs
        ToolTitleKind.SkillManage -> R.string.tools_title_skill_manage
        ToolTitleKind.SkillInstall -> R.string.tools_title_skill_install
        ToolTitleKind.Memory -> R.string.tools_title_memory
        ToolTitleKind.SkillsList,
        ToolTitleKind.SkillView,
        ToolTitleKind.SessionSearch,
        ToolTitleKind.VaultSearch,
        ToolTitleKind.VaultRead,
        ToolTitleKind.VaultMap,
        ToolTitleKind.VaultLinks,
        ToolTitleKind.VaultOrphans,
        ToolTitleKind.VaultWrite,
        ToolTitleKind.VaultAppend,
        ToolTitleKind.WebFetch,
        ToolTitleKind.ToolResultRead,
        ToolTitleKind.Explore,
        ToolTitleKind.ReadFile,
        ToolTitleKind.WriteFile,
        ToolTitleKind.EditFile,
        ToolTitleKind.DeleteFile,
        ToolTitleKind.ListDir,
        ToolTitleKind.Search,
        ToolTitleKind.Run,
        ToolTitleKind.RunServer,
        ToolTitleKind.CiRun,
        ToolTitleKind.ProcessList,
        ToolTitleKind.ProcessLogs,
        ToolTitleKind.ProcessStop,
        ToolTitleKind.Preview,
        ToolTitleKind.GitInit,
        ToolTitleKind.GithubRepoCreate,
        ToolTitleKind.GithubApi,
        ToolTitleKind.ArtifactCreate,
        ToolTitleKind.ArtifactUpdate,
        ToolTitleKind.ArtifactRead,
        ToolTitleKind.Unknown,
        -> null
    }
