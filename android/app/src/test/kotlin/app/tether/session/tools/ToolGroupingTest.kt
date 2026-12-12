package app.tether.session.tools

import app.tether.appearance.ToolDetails
import app.tether.session.agent.ToolCallUi
import app.tether.session.agent.ToolStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ToolGroupingTest {
    private fun call(
        id: String,
        tool: String,
        status: ToolStatus = ToolStatus.Succeeded,
    ) = ToolCallUi(id, tool, "target-$id", status, "", false)

    private fun ids(rows: List<CallRow>): List<String> =
        rows.flatMap { row ->
            when (row) {
                is CallRow.Single -> listOf(row.call.id)
                is CallRow.Group -> row.calls.map { it.id }
            }
        }

    @Test
    fun a_single_read_stays_a_single_row() {
        val rows = groupCalls(listOf(call("a", "read_file")))
        assertEquals(listOf<CallRow>(CallRow.Single(call("a", "read_file"))), rows)
    }

    @Test
    fun a_pair_of_reads_becomes_a_group() {
        val rows = groupCalls(listOf(call("a", "read_file"), call("b", "grep")))
        assertEquals(1, rows.size)
        assertEquals(listOf("a", "b"), ids(rows))
        assertTrue(rows.single() is CallRow.Group)
    }

    @Test
    fun an_artifact_create_stays_a_single_row_between_reads() {
        val rows =
            groupCalls(
                listOf(
                    call("a", "read_file"),
                    call("b", "artifact_create"),
                    call("c", "read_file"),
                ),
            )
        assertEquals(3, rows.size)
        assertTrue(rows.all { it is CallRow.Single })
        assertEquals(listOf("a", "b", "c"), ids(rows))
    }

    @Test
    fun an_artifact_update_is_never_folded_into_a_group() {
        val rows = groupCalls(listOf(call("a", "artifact_update"), call("b", "artifact_update")))
        assertEquals(2, rows.size)
        assertTrue(rows.all { it is CallRow.Single })
    }

    @Test
    fun a_call_awaiting_approval_breaks_a_group() {
        val rows =
            groupCalls(
                listOf(
                    call("a", "read_file"),
                    call("b", "glob"),
                    call("c", "read_file", ToolStatus.AwaitingApproval),
                    call("d", "read_file"),
                ),
            )
        assertEquals(3, rows.size)
        assertEquals(listOf("a", "b"), ids(listOf(rows[0])))
        assertTrue(rows[0] is CallRow.Group)
        assertEquals(CallRow.Single(call("c", "read_file", ToolStatus.AwaitingApproval)), rows[1])
        assertEquals(CallRow.Single(call("d", "read_file")), rows[2])
    }

    @Test
    fun a_failed_read_breaks_a_group_and_stays_single() {
        val rows =
            groupCalls(
                listOf(
                    call("a", "read_file"),
                    call("b", "read_file", ToolStatus.Failed),
                    call("c", "read_file"),
                ),
            )
        assertEquals(3, rows.size)
        assertTrue(rows.all { it is CallRow.Single })
    }

    @Test
    fun a_running_read_stays_visible_on_its_own() {
        val rows =
            groupCalls(
                listOf(
                    call("a", "read_file"),
                    call("b", "read_file"),
                    call("c", "read_file", ToolStatus.Running),
                ),
            )
        assertEquals(2, rows.size)
        assertTrue(rows[0] is CallRow.Group)
        assertEquals(CallRow.Single(call("c", "read_file", ToolStatus.Running)), rows[1])
    }

    @Test
    fun a_write_between_reads_splits_them_and_keeps_the_order() {
        val calls =
            listOf(
                call("a", "read_file"),
                call("b", "list_dir"),
                call("c", "edit_file"),
                call("d", "git_status"),
                call("e", "pr_status"),
                call("f", "run"),
            )
        val rows = groupCalls(calls)
        assertEquals(listOf("a", "b", "c", "d", "e", "f"), ids(rows))
        assertEquals(4, rows.size)
        assertTrue(rows[0] is CallRow.Group)
        assertEquals(CallRow.Single(call("c", "edit_file")), rows[1])
        assertTrue(rows[2] is CallRow.Group)
        assertEquals(CallRow.Single(call("f", "run")), rows[3])
    }

    @Test
    fun a_timed_out_or_blocked_call_breaks_a_group() {
        val rows =
            groupCalls(
                listOf(
                    call("a", "grep"),
                    call("b", "grep", ToolStatus.TimedOut),
                    call("c", "grep", ToolStatus.Blocked),
                ),
            )
        assertEquals(3, rows.size)
    }

    @Test
    fun the_summary_counts_each_kind_of_read() {
        val summary =
            groupSummary(
                listOf(
                    call("a", "read_file"),
                    call("b", "read_file"),
                    call("c", "read_file"),
                    call("d", "read_file"),
                    call("e", "grep"),
                    call("f", "glob"),
                    call("g", "list_dir"),
                    call("h", "git_log"),
                ),
            )
        assertEquals(GroupSummary(files = 4, folders = 1, searches = 2, checks = 1), summary)
    }

    @Test
    fun the_summary_parts_skip_the_zero_counts() {
        val summary = GroupSummary(files = 4, folders = 0, searches = 2, checks = 0)
        assertEquals(
            listOf(GroupPart.Files to 4, GroupPart.Searches to 2),
            summary.parts(),
        )
    }

    @Test
    fun in_compact_mode_lookups_merge_with_reads() {
        val rows =
            groupCalls(
                listOf(
                    call("a", "skills_list"),
                    call("b", "skill_view"),
                    call("c", "read_file"),
                    call("d", "process_list"),
                ),
                ToolDetails.Compact,
            )
        assertEquals(1, rows.size)
        assertEquals(listOf("a", "b", "c", "d"), ids(rows))
        assertTrue(rows.single() is CallRow.Group)
    }

    @Test
    fun in_full_mode_lookups_stay_single_cards() {
        val rows =
            groupCalls(listOf(call("a", "skills_list"), call("b", "skill_view")), ToolDetails.Full)
        assertEquals(2, rows.size)
        assertTrue(rows.all { it is CallRow.Single })
    }

    @Test
    fun a_lone_lookup_stays_one_single_row_in_compact_mode() {
        val rows = groupCalls(listOf(call("a", "skills_list")), ToolDetails.Compact)
        assertTrue(rows.single() is CallRow.Single)
    }

    @Test
    fun a_failed_lookup_stays_visible_in_compact_mode() {
        val rows =
            groupCalls(
                listOf(
                    call("a", "skills_list"),
                    call("b", "skill_view", ToolStatus.Failed),
                    call("c", "skills_list"),
                ),
                ToolDetails.Compact,
            )
        assertEquals(3, rows.size)
        assertTrue(rows.all { it is CallRow.Single })
    }

    @Test
    fun tools_that_change_things_or_use_the_network_never_merge() {
        val tools = listOf("skill_manage", "skill_install", "memory", "web_fetch", "vault_write")
        for (tool in tools) {
            val rows = groupCalls(listOf(call("a", tool), call("b", tool)), ToolDetails.Compact)
            assertTrue("$tool must stay a single card", rows.all { it is CallRow.Single })
        }
    }

    @Test
    fun the_summary_counts_lookups_apart_from_reads() {
        val summary =
            groupSummary(
                listOf(call("a", "skills_list"), call("b", "vault_read"), call("c", "read_file")),
            )
        assertEquals(
            GroupSummary(files = 1, folders = 0, searches = 0, checks = 0, lookups = 2),
            summary,
        )
        assertEquals(
            listOf(GroupPart.Files to 1, GroupPart.Lookups to 2),
            summary.parts(),
        )
    }
}
