package app.tether.search.index

import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Fails when a settings screen has no entry, so a new screen cannot ship unsearchable. */
class SettingsIndexTest {
    private val navFolder = File("src/main/kotlin/app/tether/nav")

    private val routeConstant = Regex("""const val (SETTINGS_\w*ROUTE)\s*=\s*"([^"{}]+)"""")

    @Test
    fun every_settings_route_has_at_least_one_entry() {
        val declared =
            navFolder
                .listFiles { file -> file.extension == "kt" }
                .orEmpty()
                .flatMap { routeConstant.findAll(it.readText()).toList() }
                .associate { it.groupValues[1] to it.groupValues[2] }
        assertTrue("No settings routes found in ${navFolder.absolutePath}", declared.size > 20)
        val indexed = settingsEntries.map { it.route }.toSet()
        val missing = declared.filterValues { it !in indexed }.keys
        assertTrue("Settings routes with no search entry: $missing", missing.isEmpty())
    }

    @Test
    fun the_index_is_large_and_has_no_repeated_title_on_one_route() {
        assertTrue(settingsEntries.size > 300)
        val keys = settingsEntries.map { it.route to it.title }
        assertTrue(keys.size == keys.toSet().size)
    }

    @Test
    fun about_help_and_the_skills_routes_have_entries() {
        val indexed = settingsEntries.map { it.route }.toSet()
        listOf("about", "commands/help", "skills-memory/skills", "skills-memory/memory").forEach {
            assertTrue("No entry for $it", it in indexed)
        }
    }
}
