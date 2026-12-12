package app.tether.settings

import app.tether.session.SessionMode
import org.junit.Assert.assertEquals
import org.junit.Test

class PickedModeTest {
    private class FakeProjects : ProjectDefaultsGateway {
        val saved = mutableMapOf<String, ProjectDefaults>()

        override fun load(projectId: String): ProjectDefaults =
            saved[projectId] ?: ProjectDefaults(provider = null, modelId = "keep", mode = null)

        override fun save(
            projectId: String,
            defaults: ProjectDefaults,
        ) {
            saved[projectId] = defaults
        }
    }

    @Test
    fun a_pick_on_a_chat_home_becomes_the_app_default() {
        val store = FakeSettingsStore(mode = SessionMode.ASK)
        val projects = FakeProjects()
        rememberPickedMode(store, projects, projectId = null, mode = SessionMode.AUTO)
        assertEquals(SessionMode.AUTO, store.mode)
        assertEquals(emptyMap<String, ProjectDefaults>(), projects.saved)
    }

    @Test
    fun a_pick_on_a_project_home_becomes_that_projects_default_and_keeps_its_model() {
        val store = FakeSettingsStore(mode = SessionMode.ASK)
        val projects = FakeProjects()
        rememberPickedMode(store, projects, projectId = "p1", mode = SessionMode.PLAN)
        assertEquals(SessionMode.PLAN, projects.saved.getValue("p1").mode)
        assertEquals("keep", projects.saved.getValue("p1").modelId)
        assertEquals(SessionMode.ASK, store.mode)
    }

    @Test
    fun a_bypass_pick_is_never_saved_as_a_default() {
        val store = FakeSettingsStore(mode = SessionMode.ASK)
        val projects = FakeProjects()
        rememberPickedMode(store, projects, projectId = null, mode = SessionMode.BYPASS)
        rememberPickedMode(store, projects, projectId = "p1", mode = SessionMode.BYPASS)
        assertEquals(SessionMode.ASK, store.mode)
        assertEquals(emptyMap<String, ProjectDefaults>(), projects.saved)
    }
}
