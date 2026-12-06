package app.tether.connectorplatform

import app.tether.settings.connectors.ChatConnectorKind.Discord
import app.tether.settings.connectors.ChatConnectorKind.Telegram
import org.junit.Assert.assertEquals
import org.junit.Test

class LoopPlanTest {
    @Test
    fun `a connector switched on starts and nothing stops`() {
        val plan = planLoops(wanted = setOf(Telegram), running = emptySet())

        assertEquals(setOf(Telegram), plan.start)
        assertEquals(emptySet<Any>(), plan.stop)
    }

    @Test
    fun `a connector switched off stops and the one still on keeps running`() {
        val plan = planLoops(wanted = setOf(Discord), running = setOf(Telegram, Discord))

        assertEquals(setOf(Telegram), plan.stop)
        assertEquals(emptySet<Any>(), plan.start)
    }

    @Test
    fun `loops that match the switches change nothing`() {
        val plan = planLoops(wanted = setOf(Telegram, Discord), running = setOf(Telegram, Discord))

        assertEquals(LoopPlan(stop = emptySet(), start = emptySet()), plan)
    }

    @Test
    fun `one start and one stop can happen together`() {
        val plan = planLoops(wanted = setOf(Discord), running = setOf(Telegram))

        assertEquals(LoopPlan(stop = setOf(Telegram), start = setOf(Discord)), plan)
    }
}
