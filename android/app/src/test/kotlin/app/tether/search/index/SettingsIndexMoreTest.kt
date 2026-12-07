package app.tether.search.index

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The routes the More part of the Settings index must cover, written out by hand. */
private val expectedMoreRoutes =
    setOf(
        "about",
        "commands/help",
        "agent-readiness",
        "linux",
        "schedules",
        "onboarding",
    )

class SettingsIndexMoreTest {
    @Test
    fun theListIsNotEmpty() {
        assertFalse(settingsEntriesMore.isEmpty())
    }

    @Test
    fun noEntryHasABlankRoute() {
        assertTrue(settingsEntriesMore.all { it.route.isNotBlank() })
    }

    @Test
    fun everyRouteIsOneOfTheExpectedRoutes() {
        val routes = settingsEntriesMore.map { it.route }.toSet()
        assertTrue(expectedMoreRoutes.containsAll(routes))
    }

    @Test
    fun everyExpectedRouteHasAnEntry() {
        val routes = settingsEntriesMore.map { it.route }.toSet()
        assertEquals(expectedMoreRoutes, routes)
    }
}
