package app.tether.memory

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class SkillInstallViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun preview_then_approve_calls_core_and_reports_the_installed_name() =
        runTest(dispatcher) {
            val preview = preview(canInstall = true)
            val gateway = FakeSkillsGateway().also { it.preview = preview }
            val vm = SkillInstallViewModel(gateway, dispatcher)

            vm.onUrlChange("https://github.com/acme/skill")
            vm.previewUrl()
            advanceUntilIdle()
            assertEquals(SkillInstallPhase.Preview, vm.state.value.phase)
            vm.approve()
            advanceUntilIdle()

            assertEquals("fix-tests", vm.state.value.installedName)
        }

    @Test
    fun pasted_text_goes_to_the_gateway_untrimmed_and_then_waits_for_approval() =
        runTest(dispatcher) {
            val gateway = FakeSkillsGateway().also { it.preview = preview(canInstall = true) }
            val vm = SkillInstallViewModel(gateway, dispatcher)
            val text = "---\nname: fix-tests\ndescription: Fix tests\n---\nBody\n"

            vm.showPaste(true)
            vm.onTextChange(text)
            vm.previewText()
            advanceUntilIdle()

            assertEquals(text, gateway.previewedText)
            assertEquals(SkillInstallPhase.Preview, vm.state.value.phase)
            assertTrue(vm.state.value.pasting)
        }

    @Test
    fun a_failed_text_preview_keeps_the_text_and_shows_the_problem() =
        runTest(dispatcher) {
            val gateway = FakeSkillsGateway()
            val vm = SkillInstallViewModel(gateway, dispatcher)

            vm.onTextChange("not a skill")
            vm.previewText()
            advanceUntilIdle()

            assertEquals("not a skill", vm.state.value.text)
            assertEquals(SkillInstallProblem.Unavailable, vm.state.value.problem)
            assertEquals(SkillInstallPhase.Idle, vm.state.value.phase)
        }

    @Test
    fun a_blocked_preview_cannot_be_approved() =
        runTest(dispatcher) {
            val gateway = FakeSkillsGateway().also { it.preview = preview(canInstall = false) }
            val vm = SkillInstallViewModel(gateway, dispatcher)

            vm.previewUrl()
            advanceUntilIdle()
            vm.approve()
            advanceUntilIdle()

            assertTrue(gateway.cancelled.isEmpty())
            assertFalse(vm.state.value.phase == SkillInstallPhase.Installing)
        }

    @Test
    fun cancelling_after_preview_calls_core_once() =
        runTest(dispatcher) {
            val gateway = FakeSkillsGateway().also { it.preview = preview(canInstall = true) }
            val vm = SkillInstallViewModel(gateway, dispatcher)

            vm.previewUrl()
            advanceUntilIdle()
            vm.cancel()
            advanceUntilIdle()

            assertEquals(listOf("q1"), gateway.cancelled)
        }

    @Test
    fun cancelling_after_install_does_not_cancel_the_installed_skill() =
        runTest(dispatcher) {
            val gateway = FakeSkillsGateway().also { it.preview = preview(canInstall = true) }
            val vm = SkillInstallViewModel(gateway, dispatcher)

            vm.previewUrl()
            advanceUntilIdle()
            vm.approve()
            advanceUntilIdle()
            vm.cancel()
            advanceUntilIdle()

            assertTrue(gateway.cancelled.isEmpty())
        }

    private fun preview(canInstall: Boolean) =
        SkillInstallPreview(
            id = "q1",
            name = "fix-tests",
            description = "Fix tests",
            files = listOf(SkillInstallFile("SKILL.md", 20, false)),
            findings = emptyList(),
            canInstall = canInstall,
            sourceLabel = "GitHub",
        )
}
