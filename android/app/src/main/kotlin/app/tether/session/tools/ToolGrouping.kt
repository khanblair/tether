package app.tether.session.tools

import app.tether.appearance.ToolDetails
import app.tether.session.agent.ToolCallUi
import app.tether.session.agent.ToolStatus

/** Tools that only read. Consecutive calls of these can collapse into one group. */
val READ_ONLY_TOOLS: Set<String> =
    setOf(
        "read_file",
        "glob",
        "grep",
        "list_dir",
        "git_status",
        "git_diff",
        "git_log",
        "pr_status",
        "ci_logs",
    )

/**
 * Tools that only look something up for the agent: skills, notes, past sessions, background
 * processes, and earlier output. In [ToolDetails.Compact] they merge into groups with the reads.
 * None of them changes anything or touches the network, so a successful one needs no card of its
 * own. A failed one still shows (see [GROUP_BREAKING]).
 */
val LOOKUP_TOOLS: Set<String> =
    setOf(
        "skills_list",
        "skill_view",
        "session_search",
        "vault_search",
        "vault_read",
        "vault_map",
        "vault_links",
        "vault_orphans",
        "process_list",
        "process_logs",
        "tool_result_read",
    )

/**
 * Statuses that keep a call out of a group, so it stays visible on its own. A call that waits for
 * the user, has not started, runs, or ended in a danger tone or a denial is shown as its own card.
 */
private val GROUP_BREAKING: Set<ToolStatus> =
    setOf(
        ToolStatus.Proposed,
        ToolStatus.Allowed,
        ToolStatus.AwaitingApproval,
        ToolStatus.Running,
        ToolStatus.Failed,
        ToolStatus.TimedOut,
        ToolStatus.Blocked,
        ToolStatus.Denied,
    )

/** One row of the transcript: a single call, or a collapsed group of two or more reads. */
sealed interface CallRow {
    /** One call, shown as its own card. */
    data class Single(
        val call: ToolCallUi,
    ) : CallRow

    /** Two or more consecutive read-only calls, shown as one collapsed card. */
    data class Group(
        val calls: List<ToolCallUi>,
    ) : CallRow
}

/**
 * Collapses runs of consecutive read-only calls into [CallRow.Group]s. With [ToolDetails.Compact]
 * the lookups of [LOOKUP_TOOLS] join the run. A run of fewer than two calls stays as single rows.
 * Any other call ends the run. The order of the calls is kept.
 */
fun groupCalls(
    calls: List<ToolCallUi>,
    details: ToolDetails = ToolDetails.Full,
): List<CallRow> {
    val rows = mutableListOf<CallRow>()
    val run = mutableListOf<ToolCallUi>()

    fun flush() {
        if (run.size >= MIN_GROUP_SIZE) {
            rows += CallRow.Group(run.toList())
        } else {
            run.forEach { rows += CallRow.Single(it) }
        }
        run.clear()
    }

    for (call in calls) {
        if (call.isGroupable(details)) {
            run += call
        } else {
            flush()
            rows += CallRow.Single(call)
        }
    }
    flush()
    return rows
}

private fun ToolCallUi.isGroupable(details: ToolDetails): Boolean =
    status !in GROUP_BREAKING &&
        (tool in READ_ONLY_TOOLS || (details == ToolDetails.Compact && tool in LOOKUP_TOOLS))

/** The smallest run that collapses into a group. */
const val MIN_GROUP_SIZE = 2

/**
 * The counts behind a group summary. [files] are reads, [folders] are directory listings,
 * [searches] are glob and grep, [checks] are git, pull request, and CI reads, and [lookups] are
 * the agent's own lookups of [LOOKUP_TOOLS].
 */
data class GroupSummary(
    val files: Int,
    val folders: Int,
    val searches: Int,
    val checks: Int,
    val lookups: Int = 0,
)

/** Counts the calls of a group by what they did. */
fun groupSummary(calls: List<ToolCallUi>): GroupSummary {
    fun count(vararg tools: String): Int = calls.count { it.tool in tools }
    return GroupSummary(
        files = count("read_file"),
        folders = count("list_dir"),
        searches = count("glob", "grep"),
        checks = count("git_status", "git_diff", "git_log", "pr_status", "ci_logs"),
        lookups = calls.count { it.tool in LOOKUP_TOOLS },
    )
}

/** The parts of a group summary, in reading order. */
enum class GroupPart {
    Files,
    Folders,
    Searches,
    Checks,
    Lookups,
}

/** The parts of [summary] that are not zero, with their counts. */
fun GroupSummary.parts(): List<Pair<GroupPart, Int>> =
    listOf(
        GroupPart.Files to files,
        GroupPart.Folders to folders,
        GroupPart.Searches to searches,
        GroupPart.Checks to checks,
        GroupPart.Lookups to lookups,
    ).filter { it.second > 0 }
