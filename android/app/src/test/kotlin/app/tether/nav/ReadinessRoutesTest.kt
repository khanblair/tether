package app.tether.nav

import app.tether.readiness.ReadinessIssueKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReadinessRoutesTest {
    @Test
    fun every_readiness_issue_maps_to_its_existing_fix_route() {
        assertEquals(SETTINGS_EXECUTORS_ROUTE, fixRoute(ReadinessIssueKind.LinuxNotSetUp))
        assertEquals(SETTINGS_EXECUTORS_ROUTE, fixRoute(ReadinessIssueKind.LinuxNeedsRepair))
        assertEquals(SETTINGS_EXECUTORS_ROUTE, fixRoute(ReadinessIssueKind.NetworkOff))
        assertEquals(SETTINGS_GITHUB_ROUTE, fixRoute(ReadinessIssueKind.GithubSignedOut))
        assertEquals(SETTINGS_GITHUB_ROUTE, fixRoute(ReadinessIssueKind.IdentityNotSet))
        assertNull(fixRoute(ReadinessIssueKind.NoRepository))
        assertEquals(Route.Projects.path, fixRoute(ReadinessIssueKind.WorkspaceUnavailable))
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
