package app.tether.search.index

import app.tether.nav.MEMORY_ROUTE
import app.tether.nav.SETTINGS_CONNECTORS_ROUTE
import app.tether.nav.SETTINGS_DISCORD_ROUTE
import app.tether.nav.SETTINGS_GOOGLE_ROUTE
import app.tether.nav.SETTINGS_MCP_ROUTE
import app.tether.nav.SETTINGS_TELEGRAM_ROUTE
import app.tether.nav.SKILLS_MEMORY_ROUTE
import app.tether.nav.SKILLS_ROUTE
import app.tether.nav.SKILL_INSTALL_ROUTE
import app.tether.nav.VAULT_LINT_ROUTE
import app.tether.nav.VAULT_NEW_ROUTE
import app.tether.nav.VAULT_ROUTE
import app.tether.nav.VAULT_SYNC_ROUTE
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The routes the Connect part of the Settings index must cover, written out by hand. */
private val expectedRoutes =
    setOf(
        SETTINGS_CONNECTORS_ROUTE,
        SETTINGS_TELEGRAM_ROUTE,
        SETTINGS_DISCORD_ROUTE,
        SETTINGS_GOOGLE_ROUTE,
        SETTINGS_MCP_ROUTE,
        SKILLS_MEMORY_ROUTE,
        SKILLS_ROUTE,
        SKILL_INSTALL_ROUTE,
        MEMORY_ROUTE,
        VAULT_ROUTE,
        VAULT_NEW_ROUTE,
        VAULT_SYNC_ROUTE,
        VAULT_LINT_ROUTE,
    )

/** Checks the Connect part of the Settings index. It needs no Android resources at run time. */
class SettingsIndexConnectTest {
    @Test
    fun listIsNotEmpty() {
        assertTrue(settingsEntriesConnect.isNotEmpty())
    }

    @Test
    fun noEntryHasBlankRoute() {
        assertTrue(settingsEntriesConnect.all { it.route.isNotBlank() })
    }

    @Test
    fun everyRouteIsOneWeMeant() {
        val routes = settingsEntriesConnect.map { it.route }.toSet()
        assertEquals(expectedRoutes, routes)
    }

    @Test
    fun noTitleAndRoutePairIsRepeated() {
        val pairs = settingsEntriesConnect.map { it.title to it.route }
        assertEquals(pairs.size, pairs.toSet().size)
    }
}
