package app.tether.updates

private const val SAMPLE_APK_BYTES = 18_913_626L

/** A release body as GitHub writes it: a note, a heading, linked bullets, a code span, a footer. */
private val sampleNotes =
    """
    Install tether-full-v0.9.0.apk on a phone (arm64). SHA256SUMS lists all files.

    ## What's Changed
    * Show **what is new** by @example-dev in https://github.com/example/tether/pull/30
    * Fix the `artifact_read` page by @sample-user in https://github.com/example/tether/pull/31
    * Group the search results by @example-dev in https://github.com/example/tether/pull/32

    ## New Contributors
    * @sample-user made their first contribution in https://github.com/example/tether/pull/31

    **Full Changelog**: https://github.com/example/tether/compare/v0.8.0...v0.9.0
    """.trimIndent()

/**
 * A sample release for the update prompt. A development build never checks for updates, so About
 * offers a button that shows the prompt with this release, and the previews use it too.
 */
internal val previewRelease =
    ReleaseSummary(
        version = "0.9.0",
        notes = sampleNotes,
        publishedAt = "2026-12-08",
        apkSizeBytes = SAMPLE_APK_BYTES,
    )
