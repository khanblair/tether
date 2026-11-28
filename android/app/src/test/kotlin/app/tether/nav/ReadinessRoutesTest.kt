package app.tether.nav

import app.tether.readiness.ReadinessIssueKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReadinessRoutesTest {
    @Test
    fun every_readiness_issue_maps_to_its_existing_fix_route() {
        assertEquals(SETTINGS_EXECUTORS_ROUTE, fixRoute(ReadinessIssueKind.LinuxNotSetUp, null))
        assertEquals(SETTINGS_EXECUTORS_ROUTE, fixRoute(ReadinessIssueKind.LinuxNeedsRepair, null))
        assertEquals(SETTINGS_EXECUTORS_ROUTE, fixRoute(ReadinessIssueKind.NetworkOff, null))
        assertEquals(SETTINGS_GITHUB_ROUTE, fixRoute(ReadinessIssueKind.GithubSignedOut, null))
        assertEquals(SETTINGS_GITHUB_ROUTE, fixRoute(ReadinessIssueKind.IdentityNotSet, null))
        assertNull(fixRoute(ReadinessIssueKind.NoRepository, null))
        assertEquals(Route.Projects.path, fixRoute(ReadinessIssueKind.WorkspaceUnavailable, null))
    }

    @Test
    fun the_linux_and_network_fixes_open_the_project_the_screen_is_showing() {
        val expected = "settings/executors?projectId=project%2Fone"
        assertEquals(expected, fixRoute(ReadinessIssueKind.NetworkOff, "project/one"))
        assertEquals(expected, fixRoute(ReadinessIssueKind.LinuxNotSetUp, "project/one"))
        assertEquals(expected, fixRoute(ReadinessIssueKind.LinuxNeedsRepair, "project/one"))
        assertEquals(
            SETTINGS_GITHUB_ROUTE,
            fixRoute(ReadinessIssueKind.GithubSignedOut, "project/one"),
        )
    }

    @Test
    fun doctor_path_keeps_the_session_project() {
        assertEquals(
            "agent-readiness?projectId=project%2Fone",
            readinessPath("project/one"),
        )
        assertEquals(AGENT_READINESS_ROUTE, readinessPath(null))
    }
}
