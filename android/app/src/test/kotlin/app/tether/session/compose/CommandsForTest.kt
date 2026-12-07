package app.tether.session.compose

import org.junit.Assert.assertEquals
import org.junit.Test

class CommandsForTest {
    private val builtins =
        listOf(
            "new",
            "clear",
            "compact",
            "model",
            "mode",
            "plan",
            "diff",
            "rewind",
            "commit",
            "push",
            "pr",
            "run",
            "linux",
            "ci",
            "review",
            "cost",
            "context",
            "doctor",
            "skills",
            "memory",
            "vault",
            "init",
            "export",
            "help",
        ).map { name ->
            ComposerCommand(
                name = name,
                description = name,
                argsHint = null,
                available = true,
                requires = null,
            )
        }

    private val skill =
        ComposerCommand(
            name = "fix-tests",
            description = "Fix failing tests",
            argsHint = "[target]",
            available = true,
            requires = null,
        )

    private fun names(commands: List<ComposerCommand>): List<String> = commands.map { it.name }

    @Test
    fun aProjectSessionKeepsEveryCommand() {
        val all = builtins + skill
        assertEquals(all, commandsFor(all, isChat = false))
    }

    @Test
    fun aChatDropsCommandsThatNeedAProjectOrAShell() {
        val kept = names(commandsFor(builtins + skill, isChat = true))
        val dropped =
            listOf(
                "diff",
                "commit",
                "push",
                "pr",
                "run",
                "linux",
                "ci",
                "review",
                "doctor",
                "init",
            )
        assertEquals(emptyList<String>(), kept.filter { it in dropped })
    }

    @Test
    fun aChatKeepsCommandsThatWorkWithoutAProject() {
        val kept = names(commandsFor(builtins + skill, isChat = true))
        assertEquals(
            listOf(
                "new",
                "clear",
                "compact",
                "model",
                "mode",
                "plan",
                "rewind",
                "cost",
                "context",
                "skills",
                "memory",
                "vault",
                "export",
                "help",
                "fix-tests",
            ),
            kept,
        )
    }

    @Test
    fun a_typed_project_command_is_blocked_in_a_chat() {
        assertEquals("run", chatBlockedName("/run npm test", isChat = true))
        assertEquals("diff", chatBlockedName("  /DIFF ", isChat = true))
        assertEquals("commit", chatBlockedName("/commit fix it", isChat = true))
    }

    @Test
    fun a_typed_command_is_not_blocked_in_a_project_session_or_when_it_is_allowed() {
        assertEquals(null, chatBlockedName("/run npm test", isChat = false))
        assertEquals(null, chatBlockedName("/model", isChat = true))
        assertEquals(null, chatBlockedName("/compact now", isChat = true))
    }
}
