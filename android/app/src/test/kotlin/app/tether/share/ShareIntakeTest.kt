package app.tether.share

import app.tether.session.StartResult
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream

class ShareIntakeTest {
    @Test
    fun textShareCreatesSessionWithDraft() {
        val store = RecordingStore()
        val result =
            ShareIntake({ StartResult.Started("session-1") }, store)
                .start(SharedText("  fix this bug  "), "project-1", "Attached files")

        assertEquals(ShareIntakeResult.Started("session-1", "fix this bug", null), result)
    }

    @Test
    fun fileShareCopiesAndReferencesTheFileInOrder() {
        val store = RecordingStore()
        val result =
            ShareIntake({ StartResult.Started("session-2") }, store)
                .start(
                    SharedText(
                        "inspect these",
                        attachments =
                            listOf(
                                SharedAttachment("one.txt", "text/plain", 3) {
                                    ByteArrayInputStream("one".toByteArray())
                                },
                                SharedAttachment("two.png", "image/png", 3) {
                                    ByteArrayInputStream("two".toByteArray())
                                },
                            ),
                    ),
                    "project-1",
                    "Attached files",
                ) as ShareIntakeResult.Started

        assertEquals(listOf("one.txt", "two.png"), store.names)
        assertTrue(result.draft.contains("one.txt"))
        assertEquals("/inbox/two.png", result.imagePath)
    }

    @Test
    fun oversizedShareIsRefusedBeforeCreatingSession() {
        var starts = 0
        val result =
            ShareIntake(
                {
                    starts++
                    StartResult.Started("unused")
                },
                RecordingStore(),
            ).start(
                SharedText(
                    "",
                    attachments =
                        listOf(
                            SharedAttachment(
                                "large.zip",
                                "application/zip",
                                MAX_SHARED_FILE_BYTES + 1,
                            ) {
                                ByteArrayInputStream(byteArrayOf())
                            },
                        ),
                ),
                "project-1",
                "Attached files",
            )

        assertEquals(ShareIntakeResult.TooLarge("large.zip"), result)
        assertEquals(0, starts)
    }

    @Test
    fun aSecondPendingShareReplacesTheFirst() {
        val inbox = ShareInbox()
        inbox.acceptText("first")
        inbox.acceptText("second")

        assertEquals("second", inbox.pending.value?.value)
    }

    private class RecordingStore : ShareFileStore {
        val names = mutableListOf<String>()

        override fun copyIntoInbox(
            projectId: String,
            name: String,
            open: () -> java.io.InputStream,
        ): String {
            names += name
            open().use { it.readBytes() }
            return "/inbox/$name"
        }
    }
}
