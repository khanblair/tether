package app.tether.search.index

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The routes the App part of the Settings index must cover, written out by hand. */
private val expectedRoutes =
    setOf(
        "settings",
        "providers",
        "about",
        "cost",
        "providers/ANTHROPIC",
        "settings/profile",
        "settings/appearance",
        "settings/notifications",
        "settings/permissions",
        "settings/privacy",
        "settings/battery",
        "settings/drawer",
        "settings/workspace",
        "settings/models",
        "settings/budgets",
        "settings/skills-memory",
        "settings/mcp",
        "settings/executors",
        "agent-readiness",
        "settings/quality",
        "settings/github",
        "settings/connectors",
        "settings/data",
    )

class SettingsIndexAppTest {
    @Test
    fun theListIsNotEmpty() {
        assertFalse(settingsEntriesApp.isEmpty())
    }

    @Test
    fun noEntryHasABlankRoute() {
        assertTrue(settingsEntriesApp.all { it.route.isNotBlank() })
    }

    @Test
    fun everyRouteIsOneOfTheExpectedRoutes() {
        val routes = settingsEntriesApp.map { it.route }.toSet()
        assertTrue(expectedRoutes.containsAll(routes))
    }

    @Test
    fun everyExpectedRouteHasAnEntry() {
        val routes = settingsEntriesApp.map { it.route }.toSet()
        assertEquals(expectedRoutes, routes)
    }
}
