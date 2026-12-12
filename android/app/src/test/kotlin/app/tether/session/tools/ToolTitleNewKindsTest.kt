package app.tether.session.tools

import app.tether.session.agent.ToolCallUi
import app.tether.session.agent.ToolStatus
import org.junit.Assert.assertEquals
import org.junit.Test

class ToolTitleNewKindsTest {
    @Test
    fun skill_memory_note_session_web_and_explore_tools_map_to_their_kind() {
        val table =
            mapOf(
                "skills_list" to ToolTitleKind.SkillsList,
                "skill_view" to ToolTitleKind.SkillView,
                "skill_manage" to ToolTitleKind.SkillManage,
                "skill_install" to ToolTitleKind.SkillInstall,
                "memory" to ToolTitleKind.Memory,
                "session_search" to ToolTitleKind.SessionSearch,
                "vault_search" to ToolTitleKind.VaultSearch,
                "vault_read" to ToolTitleKind.VaultRead,
                "vault_map" to ToolTitleKind.VaultMap,
                "vault_links" to ToolTitleKind.VaultLinks,
                "vault_orphans" to ToolTitleKind.VaultOrphans,
                "vault_write" to ToolTitleKind.VaultWrite,
                "vault_append" to ToolTitleKind.VaultAppend,
                "web_fetch" to ToolTitleKind.WebFetch,
                "tool_result_read" to ToolTitleKind.ToolResultRead,
                "explore" to ToolTitleKind.Explore,
            )
        table.forEach { (tool, kind) -> assertEquals(tool, kind, toolTitleKind(tool)) }
    }

    @Test
    fun human_tool_name_turns_underscores_into_spaces_in_lower_case() {
        assertEquals("skills list", humanToolName("skills_list"))
        assertEquals("mystery", humanToolName("Mystery"))
        assertEquals("mystery tool", humanToolName("MYSTERY_TOOL"))
    }

    @Test
    fun skill_manage_target_drops_the_skill_prefix() {
        val call =
            ToolCallUi(
                "3",
                "skill_manage",
                "skill create tdd (+12 lines)",
                ToolStatus.Succeeded,
                "",
                false,
            )
        assertEquals("create tdd (+12 lines)", toolTitle(call).target)
    }

    @Test
    fun memory_target_drops_the_memory_prefix() {
        val call = ToolCallUi("4", "memory", "memory: use tabs", ToolStatus.Succeeded, "", false)
        assertEquals("use tabs", toolTitle(call).target)
    }

    @Test
    fun list_style_tools_have_an_empty_target() {
        val call = ToolCallUi("5", "skills_list", "some query", ToolStatus.Running, "", false)
        assertEquals("", toolTitle(call).target)
    }

    @Test
    fun an_unknown_tool_keeps_its_raw_name_as_the_tool_field() {
        val call = ToolCallUi("6", "skills_list_x", "", ToolStatus.Running, "", false)
        assertEquals(ToolTitleKind.Unknown, toolTitle(call).kind)
        assertEquals("skills_list_x", toolTitle(call).tool)
    }
}
