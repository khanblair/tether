package app.tether.git.commit

import app.tether.git.FakeGitGateway
import app.tether.git.GitFailure
import app.tether.git.GitFailureException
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

    @Test
    fun commit_sends_the_message_and_reports_the_new_commit_id() {
        gateway.draft = "feat: update a.kt"
        gateway.commitId = "9a8b7c6d5e4f"
        createViewModel()

        vm.commit()
        dispatcher.scheduler.runCurrent()

        assertEquals(listOf(PROJECT to "feat: update a.kt"), gateway.committed)
        val state = vm.state.value
        assertEquals("9a8b7c6d5e4f", state.committedId)
        assertFalse(state.committing)
        assertFalse(state.canCommit)
    }

    @Test
    fun a_second_commit_while_one_runs_or_after_it_worked_does_nothing() {
        gateway.draft = "feat: update a.kt"
        createViewModel()

        vm.commit()
        vm.commit()
        dispatcher.scheduler.runCurrent()
        vm.commit()
        dispatcher.scheduler.runCurrent()

        assertEquals(1, gateway.committed.size)
    }

    @Test
    fun a_blocked_commit_keeps_the_sheet_open_with_the_findings() {
        gateway.draft = "feat: update a.kt"
        val findings = listOf("slop.banned_word: README.md", "smell.function_length: a.rs")
        gateway.commitFailure =
            GitFailureException(GitFailure.CommitBlocked, findings = findings)
        createViewModel()

        vm.commit()
        dispatcher.scheduler.runCurrent()

        val state = vm.state.value
        assertEquals(GitFailure.CommitBlocked, state.commitFailure)
        assertEquals(findings, state.commitFindings)
        assertEquals(null, state.committedId)
        assertFalse(state.committing)
        assertEquals("feat: update a.kt", state.message)
        assertTrue(state.canCommit)
    }

    @Test
    fun a_missing_identity_is_reported_and_the_next_try_clears_it() {
        gateway.draft = "feat: update a.kt"
        gateway.commitFailure = GitFailureException(GitFailure.NoIdentity)
        createViewModel()

        vm.commit()
        dispatcher.scheduler.runCurrent()
        assertEquals(GitFailure.NoIdentity, vm.state.value.commitFailure)

        gateway.commitFailure = null
        vm.commit()
        dispatcher.scheduler.runCurrent()

        assertEquals(null, vm.state.value.commitFailure)
        assertEquals(gateway.commitId, vm.state.value.committedId)
    }

    @Test
    fun commit_does_nothing_while_a_finding_blocks_the_message() {
        gateway.draft = "feat: update a.kt"
        gateway.findingsFor = { listOf(BANNED) }
        createViewModel()

        vm.commit()
        dispatcher.scheduler.runCurrent()

        assertTrue(gateway.committed.isEmpty())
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
