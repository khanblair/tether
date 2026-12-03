package app.tether.session.compose

import app.tether.session.compose.CommandEffect.ClearContext
import app.tether.session.compose.CommandEffect.Compact
import app.tether.session.compose.CommandEffect.ExportSession
import app.tether.session.compose.CommandEffect.NewSession
import app.tether.session.compose.CommandEffect.OpenModeSheet
import app.tether.session.compose.CommandEffect.OpenModelSheet
import app.tether.session.compose.CommandEffect.OpenRewindSheet
import app.tether.session.compose.CommandEffect.OpenScreen
import app.tether.session.compose.CommandEffect.Review
import app.tether.session.compose.CommandEffect.RunUserCommand
import app.tether.session.compose.CommandEffect.SendPrompt
import app.tether.session.compose.CommandEffect.SetPlanMode
import app.tether.session.compose.CommandEffect.Unsupported
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class CommandEffectTest {
    private fun resolved(
        name: String,
        kind: String,
        arguments: String = "",
        prompt: String? = null,
    ) = CommandResolution.Resolved(name, arguments, kind, prompt)

    @Test fun newClearPlanAndExportAreCoreActions() {
        assertEquals(NewSession, commandEffectOf(resolved("new", "action")))
        assertEquals(ClearContext, commandEffectOf(resolved("clear", "action")))
        assertEquals(SetPlanMode, commandEffectOf(resolved("plan", "action")))
        assertEquals(ExportSession, commandEffectOf(resolved("export", "action")))
    }

    @Test fun modelModeAndRewindOpenTheirSheets() {
        assertEquals(OpenModelSheet, commandEffectOf(resolved("model", "open")))
        assertEquals(OpenModeSheet, commandEffectOf(resolved("mode", "open")))
        assertEquals(OpenRewindSheet, commandEffectOf(resolved("rewind", "open")))
    }

    @Test fun screenCommandsOpenTheirScreen() {
        assertEquals(OpenScreen(CommandScreen.Diff, ""), commandEffectOf(resolved("diff", "open")))
        assertEquals(
            OpenScreen(CommandScreen.Linux, ""),
            commandEffectOf(resolved("linux", "open")),
        )
        assertEquals(OpenScreen(CommandScreen.CiRuns, ""), commandEffectOf(resolved("ci", "open")))
        assertEquals(OpenScreen(CommandScreen.Cost, ""), commandEffectOf(resolved("cost", "open")))
        assertEquals(
            OpenScreen(CommandScreen.Context, ""),
            commandEffectOf(resolved("context", "open")),
        )
        assertEquals(
            OpenScreen(CommandScreen.Memory, ""),
            commandEffectOf(resolved("memory", "open")),
        )
        assertEquals(OpenScreen(CommandScreen.Help, ""), commandEffectOf(resolved("help", "open")))
        assertEquals(
            OpenScreen(CommandScreen.Doctor, ""),
            commandEffectOf(resolved("doctor", "open")),
        )
    }

    @Test fun skillsAndVaultKeepTheirArguments() {
        assertEquals(
            OpenScreen(CommandScreen.Skills, "fix-tests"),
            commandEffectOf(resolved("skills", "open", arguments = "fix-tests")),
        )
        assertEquals(
            OpenScreen(CommandScreen.Vault, "lint"),
            commandEffectOf(resolved("vault", "open", arguments = "lint")),
        )
    }

    @Test fun promptCommandsSendTheFinishedPrompt() {
        val prompts =
            listOf(
                "commit" to
                    "Write a commit message for the current changes, then commit them. fix typo",
                "push" to "Push the current branch. origin",
                "pr" to "Draft and open a pull request for the current changes. ",
                "init" to "Inspect the repository manifests. ",
            )
        for ((name, text) in prompts) {
            assertEquals(SendPrompt(text), commandEffectOf(resolved(name, "prompt", prompt = text)))
        }
    }

    @Test fun reviewResolvesToTheReviewEffect() {
        assertEquals(Review, commandEffectOf(resolved("review", "review")))
    }

    @Test fun promptCommandWithoutPromptTextIsUnsupported() {
        assertEquals(
            Unsupported("commit"),
            commandEffectOf(resolved("commit", "prompt", prompt = null)),
        )
    }

    @Test fun runAndCompactReachTheSessionCore() {
        assertEquals(
            RunUserCommand("ls"),
            commandEffectOf(resolved("run", "run", arguments = "ls")),
        )
        assertEquals(Compact("now"), commandEffectOf(resolved("compact", "compact", "now")))
    }

    @Test fun unknownNameIsUnsupportedAndNeverAPrompt() {
        assertEquals(
            Unsupported("frobnicate"),
            commandEffectOf(resolved("frobnicate", "prompt", prompt = "Do it.")),
        )
    }

    @Test fun skillCommandSendsItsPromptWhateverItsName() {
        val text = "Use the \"tdd\" skill for this request. Load it first with skill_view."
        assertEquals(
            SendPrompt(text),
            commandEffectOf(resolved("tdd", "skill", arguments = "fix it", prompt = text)),
        )
    }

    @Test fun skillCommandWithoutPromptTextIsUnsupported() {
        assertEquals(
            Unsupported("tdd"),
            commandEffectOf(resolved("tdd", "skill", prompt = null)),
        )
    }

    @Test fun kindMismatchIsUnsupported() {
        assertEquals(Unsupported("new"), commandEffectOf(resolved("new", "open")))
        assertEquals(Unsupported("diff"), commandEffectOf(resolved("diff", "action")))
        assertEquals(Unsupported("commit"), commandEffectOf(resolved("commit", "action")))
        assertEquals(
            Unsupported("model"),
            commandEffectOf(resolved("model", "prompt", prompt = "x")),
        )
    }

    @Test fun everyCoreBuiltInNameResolvesToAnAppEffect() {
        for (name in CORE_BUILTIN_NAMES) {
            val kind = if (name in PROMPT_COMMANDS) "prompt" else CORE_KINDS[name].orEmpty()
            val effect =
                commandEffectOf(resolved(name, kind, arguments = "value", prompt = "prompt"))
            assertFalse("/$name fell through", effect is Unsupported)
        }
    }

    private companion object {
        val CORE_BUILTIN_NAMES =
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
            )
        val PROMPT_COMMANDS = setOf("commit", "push", "pr", "init")
        val CORE_KINDS =
            mapOf(
                "new" to "action",
                "clear" to "action",
                "compact" to "compact",
                "model" to "open",
                "mode" to "open",
                "plan" to "action",
                "diff" to "open",
                "rewind" to "open",
                "run" to "run",
                "linux" to "open",
                "ci" to "open",
                "cost" to "open",
                "context" to "open",
                "doctor" to "open",
                "skills" to "open",
                "memory" to "open",
                "vault" to "open",
                "export" to "action",
                "help" to "open",
                "review" to "review",
            )
    }
}
