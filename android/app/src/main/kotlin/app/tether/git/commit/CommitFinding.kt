package app.tether.git.commit

/** One prose finding on a commit message, such as a banned word. */
data class CommitFinding(
    /** Stable rule id from the core. */
    val ruleId: String,
    /** The one-based line of the message the finding is on. */
    val line: Int,
    /** Plain-language text that names the word and says why it is flagged. */
    val message: String,
    /** True when the message must not be committed while this finding stands. */
    val blocking: Boolean,
)
