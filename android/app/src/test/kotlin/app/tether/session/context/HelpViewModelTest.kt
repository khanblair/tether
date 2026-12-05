package app.tether.session.context

import app.tether.session.compose.CommandResolution
import app.tether.session.compose.CommandsGateway
import app.tether.session.compose.ComposerCommand
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class HelpViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private val commands =
        listOf(
            ComposerCommand("clear", "Clear context", null, true, null),
            ComposerCommand("compact", "Summarize the context now", "[focus]", true, null),
            ComposerCommand("commit", "Commit the changes", null, false, "Git"),
            ComposerCommand("tdd", "Test-driven steps", null, true, null),
        )

    private class FakeCommands(
        var items: List<ComposerCommand>?,
    ) : CommandsGateway {
        override fun commands(): List<ComposerCommand> = items ?: error("commands are down")

        override fun resolve(input: String): CommandResolution =
            CommandResolution.Unavailable(input)
    }

    private fun viewModel(gateway: CommandsGateway): HelpViewModel {
        val vm = HelpViewModel(gateway, io = dispatcher)
        dispatcher.scheduler.advanceUntilIdle()
        return vm
    }

    @Test
    fun the_list_is_loading_until_the_first_read_finishes() {
        val vm = HelpViewModel(FakeCommands(commands), io = dispatcher)
        assertTrue(vm.state.value.loading)
        dispatcher.scheduler.advanceUntilIdle()
        assertFalse(vm.state.value.loading)
        assertFalse(vm.state.value.failed)
    }

    @Test
    fun commands_are_grouped_and_skills_go_last() {
        val groups = viewModel(FakeCommands(commands)).state.value.groups
        assertEquals(
            listOf(HelpGroup.Session, HelpGroup.Project, HelpGroup.Skills),
            groups.map { it.group },
        )
        assertEquals(
            listOf("clear", "compact"),
            groups.first().commands.map { it.name },
        )
        assertEquals(listOf("tdd"), groups.last().commands.map { it.name })
    }

    @Test
    fun an_off_command_stays_in_the_list_with_its_reason() {
        val groups = viewModel(FakeCommands(commands)).state.value.groups
        val commit = groups.flatMap { it.commands }.single { it.name == "commit" }
        assertFalse(commit.available)
        assertEquals("Git", commit.requires)
    }

    @Test
    fun a_failed_read_shows_the_failure_and_retry_reads_again() {
        val gateway = FakeCommands(null)
        val vm = viewModel(gateway)
        assertTrue(vm.state.value.failed)
        assertFalse(vm.state.value.loading)

        gateway.items = commands
        vm.retry()
        dispatcher.scheduler.advanceUntilIdle()
        assertFalse(vm.state.value.failed)
        assertEquals(3, vm.state.value.groups.size)
    }
}
