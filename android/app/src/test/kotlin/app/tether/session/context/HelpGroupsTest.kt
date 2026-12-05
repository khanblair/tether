package app.tether.session.context

import app.tether.session.compose.ComposerCommand
import org.junit.Assert.assertEquals
import org.junit.Test

class HelpGroupsTest {
    private fun command(name: String) = ComposerCommand(name, "$name help", null, true, null)

    @Test
    fun every_builtin_name_is_in_a_group_other_than_skills() {
        val builtin =
            listOf(
                "new",
                "clear",
                "compact",
                "model",
                "mode",
                "plan",
                "rewind",
                "export",
                "diff",
                "commit",
                "push",
                "pr",
                "init",
                "review",
                "ci",
                "run",
                "linux",
                "cost",
                "context",
                "doctor",
                "memory",
                "vault",
                "help",
            )
        val groups = groupHelpCommands(builtin.map { command(it) })
        val expected = setOf(HelpGroup.Session, HelpGroup.Project, HelpGroup.Tools)
        assertEquals(expected, groups.map { it.group }.toSet())
        assertEquals(builtin.size, groups.sumOf { it.commands.size })
    }

    @Test
    fun an_unknown_name_is_an_installed_skill() {
        val groups = groupHelpCommands(listOf(command("skills"), command("caveman")))
        val skills = groups.single { it.group == HelpGroup.Skills }
        assertEquals(listOf("skills", "caveman"), skills.commands.map { it.name })
    }

    @Test
    fun empty_groups_are_left_out_and_the_order_is_fixed() {
        val groups = groupHelpCommands(listOf(command("doctor"), command("new")))
        assertEquals(listOf(HelpGroup.Session, HelpGroup.Tools), groups.map { it.group })
    }

    @Test
    fun no_commands_give_no_groups() {
        assertEquals(emptyList<HelpCommandGroup>(), groupHelpCommands(emptyList()))
    }
}
