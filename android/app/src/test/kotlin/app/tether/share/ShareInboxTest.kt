package app.tether.share

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ShareInboxTest {
    @Test
    fun trimsCapsAndResetsProjectWhenAnotherShareArrives() {
        val inbox = ShareInbox()
        inbox.acceptText("  first  ")
        inbox.chooseProject("project-1")
        inbox.acceptText("x".repeat(40_000))
        assertNull(inbox.pending.value?.projectId)
        assertEquals(
            32_768,
            inbox.pending.value
                ?.value
                ?.length,
        )
        inbox.clear()
        assertNull(inbox.pending.value)
    }

    @Test
    fun readsOnlyContentUrisOfOtherApps() {
        val own = "io.github.khanblair.tether.full"
        assertTrue(isShareableUri("content", "com.android.providers.media.documents", own))
        assertTrue(isShareableUri("CONTENT", "media", own))
        assertFalse(isShareableUri("file", null, own))
        assertFalse(isShareableUri("file", "", own))
        assertFalse(isShareableUri(null, "media", own))
        assertFalse(isShareableUri("content", "$own.fileprovider", own))
        assertFalse(isShareableUri("content", "${own.uppercase()}.FILEPROVIDER", own))
        assertFalse(isShareableUri("android.resource", "media", own))
    }
}
