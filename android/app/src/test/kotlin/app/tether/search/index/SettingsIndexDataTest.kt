package app.tether.search.index

import app.tether.nav.Route
import app.tether.nav.SETTINGS_BACKUP_ROUTE
import app.tether.nav.SETTINGS_CI_RUNS_ROUTE
import app.tether.nav.SETTINGS_DATA_ROUTE
import app.tether.nav.SETTINGS_EXECUTORS_ROUTE
import app.tether.nav.SETTINGS_GITHUB_ROUTE
import app.tether.nav.SETTINGS_GIT_IDENTITY_ROUTE
import app.tether.nav.SETTINGS_QUALITY_ROUTE
import app.tether.nav.SETTINGS_STORAGE_HISTORY_ROUTE
import app.tether.nav.SETTINGS_STORAGE_LINUX_ROUTE
import app.tether.nav.SETTINGS_STORAGE_PACKS_ROUTE
import app.tether.nav.SETTINGS_STORAGE_PROJECTS_ROUTE
import app.tether.nav.SETTINGS_STORAGE_REWIND_ROUTE
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SettingsIndexDataTest {
    @Test
    fun `the Data index is not empty`() {
        assertTrue(settingsEntriesData.isNotEmpty())
    }

    @Test
    fun `no Data index entry has a blank route`() {
        assertTrue(settingsEntriesData.all { it.route.isNotBlank() })
    }

    @Test
    fun `the Data index covers exactly the routes it was written for`() {
        val expected =
            setOf(
                SETTINGS_DATA_ROUTE,
                SETTINGS_BACKUP_ROUTE,
                SETTINGS_STORAGE_HISTORY_ROUTE,
                SETTINGS_STORAGE_REWIND_ROUTE,
                SETTINGS_STORAGE_LINUX_ROUTE,
                SETTINGS_STORAGE_PACKS_ROUTE,
                SETTINGS_STORAGE_PROJECTS_ROUTE,
                SETTINGS_EXECUTORS_ROUTE,
                SETTINGS_CI_RUNS_ROUTE,
                SETTINGS_GITHUB_ROUTE,
                SETTINGS_GIT_IDENTITY_ROUTE,
                SETTINGS_QUALITY_ROUTE,
                Route.CloneProject.path,
            )
        assertEquals(expected, settingsEntriesData.map { it.route }.toSet())
    }

    @Test
    fun `no Data index entry repeats the same title on the same route`() {
        val pairs = settingsEntriesData.map { it.route to it.title }
        assertEquals(pairs.size, pairs.toSet().size)
    }
}
