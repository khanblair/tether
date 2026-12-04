package app.tether.session

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ComposerSendRuleTest {
    @Test
    fun textCanSendWhenNothingBlocksIt() {
        assertTrue(composerCanSend("hello", image = null, sendBlocked = false))
    }

    @Test
    fun anApprovalBlocksTheSend() {
        assertFalse(composerCanSend("hello", image = null, sendBlocked = true))
    }

    @Test
    fun aStagedImageCanSendWithOrWithoutText() {
        assertFalse(composerCanSend("  ", image = null, sendBlocked = false))
        assertTrue(composerCanSend("hello", image = "content://img", sendBlocked = false))
        assertTrue(composerCanSend("  ", image = "content://img", sendBlocked = false))
    }

    @Test
    fun anUnsupportedModelBlocksAnImageSend() {
        assertFalse(
            composerCanSend(
                input = "hello",
                hasImages = true,
                sendBlocked = false,
                supportsImages = false,
            ),
        )
    }

    @Test
    fun aModelWithoutImageSupportStillSendsText() {
        assertTrue(
            composerCanSend(
                input = "hello",
                hasImages = false,
                sendBlocked = false,
                supportsImages = false,
            ),
        )
    }

    @Test
    fun aModelWithoutImageSupportBlocksAnImageOnlySend() {
        assertFalse(
            composerCanSend(
                input = "  ",
                hasImages = true,
                sendBlocked = false,
                supportsImages = false,
            ),
        )
    }
}
