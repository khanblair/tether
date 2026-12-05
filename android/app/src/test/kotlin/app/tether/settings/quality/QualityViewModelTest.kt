package app.tether.settings.quality

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class QualityViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun viewModel(
        gateway: FakeQualityGateway,
        projectId: String? = PROJECT,
    ): QualityViewModel =
        QualityViewModel(gateway, projectId, dispatcher).also {
            dispatcher.scheduler.advanceUntilIdle()
        }

    private fun QualityViewModel.content(): QualityContent =
        (state.value.screen as QualityScreenState.Content).content

    private fun QualityViewModel.limitOf(ruleId: String): Int? = content().rowFor(ruleId)?.limit

    @Test
    fun the_list_loads_each_rule_with_its_effective_limit() {
        val vm = viewModel(FakeQualityGateway())

        val content = vm.content()
        assertEquals(
            listOf("smell.function_length", "smell.magic_number"),
            content.smell.map { it.ruleId },
        )
        assertEquals(listOf("slop.generic_name"), content.slop.map { it.ruleId })
        assertEquals(50, vm.limitOf("smell.function_length"))
        assertEquals(2, content.onCount(QualityFamily.Smell))
        assertEquals(1, content.onCount(QualityFamily.Slop))
    }

    @Test
    fun no_open_project_shows_the_no_project_state_and_reads_nothing() {
        val gateway = FakeQualityGateway()
        val vm = viewModel(gateway, projectId = null)

        assertEquals(QualityScreenState.NoProject, vm.state.value.screen)
    }

    @Test
    fun a_failed_load_shows_the_failure_and_retry_loads_the_rules() {
        val gateway = FakeQualityGateway().apply { loadFailure = QualityFailure.Unavailable }
        val vm = viewModel(gateway)
        assertEquals(
            QualityScreenState.Failed(QualityFailure.Unavailable),
            vm.state.value.screen,
        )

        gateway.loadFailure = null
        vm.retry()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(50, vm.limitOf("smell.function_length"))
    }

    @Test
    fun a_valid_edit_saves_the_limit_and_shows_the_new_value() {
        val gateway = FakeQualityGateway()
        val vm = viewModel(gateway)

        vm.openEditor("smell.function_length")
        vm.editText("80")
        vm.save()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(listOf(Triple(PROJECT, "function_lines", 80)), gateway.saves)
        assertNull(vm.state.value.editor)
        assertEquals(80, vm.limitOf("smell.function_length"))
    }

    @Test
    fun an_invalid_value_shows_its_reason_and_is_not_saved() {
        val gateway = FakeQualityGateway()
        val vm = viewModel(gateway)
        vm.openEditor("smell.function_length")

        vm.editText("12a")
        vm.save()
        assertEquals(
            QualityInputError.NotWhole,
            vm.state.value.editor
                ?.inputError,
        )

        vm.editText("0")
        vm.save()
        assertEquals(
            QualityInputError.OutOfRange,
            vm.state.value.editor
                ?.inputError,
        )

        vm.editText("   ")
        vm.save()
        assertEquals(
            QualityInputError.Empty,
            vm.state.value.editor
                ?.inputError,
        )

        dispatcher.scheduler.advanceUntilIdle()
        assertTrue(gateway.saves.isEmpty())
    }

    @Test
    fun reset_removes_the_project_limit_so_the_default_applies() {
        val gateway =
            FakeQualityGateway(
                current = QualitySettings(mapOf("function_lines" to 80), emptySet()),
            )
        val vm = viewModel(gateway)
        assertEquals(80, vm.limitOf("smell.function_length"))

        vm.openEditor("smell.function_length")
        vm.resetToDefault()
        dispatcher.scheduler.advanceUntilIdle()

        assertEquals(listOf(PROJECT to "function_lines"), gateway.resets)
        assertNull(vm.state.value.editor)
        assertEquals(50, vm.limitOf("smell.function_length"))
    }

    @Test
    fun a_failed_save_keeps_the_old_value_and_shows_the_failure() {
        val gateway =
            FakeQualityGateway().apply { writeFailure = QualityFailure.SaveUnsupported }
        val vm = viewModel(gateway)
        vm.openEditor("smell.function_length")
        vm.editText("80")

        vm.save()
        dispatcher.scheduler.advanceUntilIdle()

        val editor = vm.state.value.editor
        assertEquals(QualityFailure.SaveUnsupported, editor?.failure)
        assertEquals(false, editor?.saving)
        assertEquals("80", editor?.text)
        assertEquals(50, vm.limitOf("smell.function_length"))
    }

    @Test
    fun a_rule_without_a_limit_opens_no_editor() {
        val vm = viewModel(FakeQualityGateway())

        vm.openEditor("smell.magic_number")

        assertNull(vm.state.value.editor)
    }

    private companion object {
        const val PROJECT = "tether"
    }
}
