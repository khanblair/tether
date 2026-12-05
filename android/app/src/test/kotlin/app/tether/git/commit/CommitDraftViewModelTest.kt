package app.tether.git.commit

import app.tether.git.FakeGitGateway
import app.tether.git.GitFailure
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class CommitDraftViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val gateway = FakeGitGateway()
    private lateinit var vm: CommitDraftViewModel

    @Before
    fun setUp() {
        Dispatchers.setMain(dispatcher)
    }

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun createViewModel() {
        vm = CommitDraftViewModel(PROJECT, gateway, io = dispatcher)
        dispatcher.scheduler.runCurrent()
    }

    @Test
    fun the_draft_loads_into_the_message_and_is_checked() {
        gateway.draft = "feat: update a.kt"

        createViewModel()

        val state = vm.state.value
        assertEquals(DraftPhase.Ready, state.phase)
        assertEquals("feat: update a.kt", state.message)
        assertEquals(listOf("feat: update a.kt"), gateway.checkedMessages)
        assertTrue(state.canCommit)
    }

    @Test
    fun an_edit_is_checked_again_and_the_new_findings_replace_the_old() {
        gateway.draft = "feat: update a.kt"
        createViewModel()

        vm.onMessageChange("fix: correct the parser")
        dispatcher.scheduler.runCurrent()

        assertEquals("fix: correct the parser", gateway.checkedMessages.last())
        assertEquals("fix: correct the parser", vm.state.value.checkedMessage)
        assertTrue(
            vm.state.value.findings
                .isEmpty(),
        )
    }

    @Test
    fun a_banned_word_blocks_commit_until_it_is_removed() {
        gateway.draft = "feat: update a.kt"
        gateway.findingsFor = { message ->
            if ("synergy" in message) listOf(BANNED) else emptyList()
        }
        createViewModel()

        vm.onMessageChange("feat: add synergy to the parser")
        dispatcher.scheduler.runCurrent()

        val blocked = vm.state.value
        assertEquals(listOf(BANNED), blocked.findings)
        assertFalse(blocked.canCommit)

        vm.onMessageChange("feat: add the parser")
        dispatcher.scheduler.runCurrent()

        assertTrue(
            vm.state.value.findings
                .isEmpty(),
        )
        assertTrue(vm.state.value.canCommit)
    }

    @Test
    fun an_empty_message_keeps_commit_off() {
        gateway.draft = ""
        createViewModel()

        assertFalse(vm.state.value.canCommit)
    }

    @Test
    fun a_failed_draft_lets_the_user_type_their_own_message() {
        gateway.draftFailure = GitFailure.Unavailable
        createViewModel()

        assertEquals(DraftPhase.Failed, vm.state.value.phase)
        assertFalse(vm.state.value.canCommit)

        vm.onMessageChange("docs: explain the sheet")
        dispatcher.scheduler.runCurrent()

        assertEquals("docs: explain the sheet", vm.state.value.message)
        assertTrue(vm.state.value.canCommit)
    }

    @Test
    fun try_again_loads_the_draft_and_keeps_text_the_user_typed() {
        gateway.draftFailure = GitFailure.Unavailable
        createViewModel()
        vm.onMessageChange("docs: explain the sheet")
        dispatcher.scheduler.runCurrent()

        gateway.draftFailure = null
        gateway.draft = "feat: update a.kt"
        vm.retryDraft()
        dispatcher.scheduler.runCurrent()

        assertEquals(2, gateway.draftCalls)
        assertEquals(DraftPhase.Ready, vm.state.value.phase)
        assertEquals("docs: explain the sheet", vm.state.value.message)
    }

    @Test
    fun a_failed_check_keeps_commit_off() {
        gateway.draft = "feat: update a.kt"
        createViewModel()

        gateway.checkFailure = GitFailure.Unavailable
        vm.onMessageChange("feat: add the parser")
        dispatcher.scheduler.runCurrent()

        assertTrue(vm.state.value.checkFailed)
        assertFalse(vm.state.value.canCommit)
    }

    private companion object {
        const val PROJECT = "project-1"
        val BANNED =
            CommitFinding(
                ruleId = "prose.banned_word",
                line = 1,
                message = "\"synergy\" is a banned word. Name the change instead.",
                blocking = true,
            )
    }
}
