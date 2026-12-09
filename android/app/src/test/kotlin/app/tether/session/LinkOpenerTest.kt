package app.tether.session

import app.tether.preview.RequestDecision
import app.tether.preview.ServerOrigin
import app.tether.preview.requestDecision
import app.tether.session.servers.ServerPreviewTarget
import app.tether.session.servers.ServerProcess
import app.tether.session.servers.ServerState
import app.tether.session.servers.ServerStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class LinkOpenerTest {
    private fun server(
        id: String,
        port: Int?,
        status: ServerStatus = ServerStatus.Running,
    ) = ServerProcess(id, "npm run dev", status, port?.toUShort())

    @Test fun onlyWebLinksOpen() {
        assertTrue(isOpenableLink("https://example.com"))
        assertTrue(isOpenableLink("http://localhost:5173"))
        assertFalse(isOpenableLink("javascript:alert(1)"))
        assertFalse(isOpenableLink("file:///etc/passwd"))
        assertFalse(isOpenableLink("docs/readme.md"))
        assertFalse(isOpenableLink("vault-note:2"))
    }

    @Test fun aLocalLinkYieldsItsPort() {
        assertEquals(5173, localLinkPort("http://localhost:5173/"))
        assertEquals(5173, localLinkPort("http://127.0.0.1:5173/app?x=1"))
        assertEquals(8080, localLinkPort("http://0.0.0.0:8080"))
        assertEquals(3000, localLinkPort("http://[::1]:3000/"))
        assertEquals(80, localLinkPort("http://localhost/"))
    }

    @Test fun aWebLinkHasNoLocalPort() {
        assertNull(localLinkPort("https://example.com:5173/"))
        assertNull(localLinkPort("https://localhost:5173/"))
        assertNull(localLinkPort("http://192.168.1.5:5173/"))
        assertNull(localLinkPort("http://exa mple.com"))
    }

    @Test fun aLinkToARunningServerOpensItsPreview() {
        val state = ServerState(processes = listOf(server("p1", 5173)))

        assertEquals(
            ServerPreviewTarget.Server("http://127.0.0.1:5173/", "p1"),
            previewForLink("http://localhost:5173/", state),
        )
    }

    @Test fun aLocalLinkToAStoppedServerOrAnUnownedPortStillOpensThePreview() {
        val state =
            ServerState(
                processes = listOf(server("p1", 5173, ServerStatus.Stopped), server("p2", 4000)),
            )

        assertEquals(
            ServerPreviewTarget.Server("http://127.0.0.1:5173/", NO_PROCESS),
            previewForLink("http://localhost:5173/", state),
        )
        assertEquals(
            ServerPreviewTarget.Server("http://127.0.0.1:9999/", NO_PROCESS),
            previewForLink("http://127.0.0.1:9999/", state),
        )
    }

    @Test fun aLocalLinkOpensThePreviewWhenNoServerIsKnown() {
        assertEquals(
            ServerPreviewTarget.Server("http://127.0.0.1:5173/", NO_PROCESS),
            previewForLink("http://127.0.0.1:5173/", ServerState()),
        )
    }

    @Test fun everyLocalHostIsRewrittenToTheLoopbackOriginKeepingPathAndQuery() {
        val state = ServerState()

        assertEquals(
            "http://127.0.0.1:5173/docs/a%20b?x=1&y=2",
            previewForLink("http://localhost:5173/docs/a%20b?x=1&y=2", state)?.url,
        )
        assertEquals("http://127.0.0.1:8080", previewForLink("http://0.0.0.0:8080", state)?.url)
        assertEquals("http://127.0.0.1:3000/", previewForLink("http://[::1]:3000/", state)?.url)
        assertEquals(
            "http://127.0.0.1:5173/app",
            previewForLink("http://user:pw@localhost:5173/app#section", state)?.url,
        )
    }

    @Test fun aRewrittenLinkPassesThePreviewRequestPolicy() {
        val links =
            listOf(
                "http://localhost:5173/",
                "http://0.0.0.0:5173/app?x=1",
                "http://[::1]:5173/",
                "http://127.0.0.1:5173",
            )

        links.forEach { link ->
            val url = previewForLink(link, ServerState())!!.url
            val decision = requestDecision(url, false, ServerOrigin(5173))
            assertEquals(link, RequestDecision.Pass, decision)
        }
    }

    @Test fun aWebLinkNeverOpensThePreview() {
        val state = ServerState(processes = listOf(server("p2", 4000)))

        assertNull(previewForLink("https://example.com:4000/", state))
        assertNull(previewForLink("http://192.168.1.5:4000/", state))
    }
}
