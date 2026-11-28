package app.tether.memory

import app.tether.core.generated.VaultLinkView
import app.tether.core.generated.VaultNoteView
import app.tether.core.generated.VaultRuntime
import app.tether.core.generated.VaultRuntimeException

/** A note in the vault, with the fields the screens show. [source] is the whole Markdown file. */
data class VaultNote(
    val path: String,
    val title: String,
    val description: String,
    val noteType: String?,
    val tags: List<String>,
    val aliases: List<String>,
    val updated: String?,
    val headings: List<String>,
    val source: String,
)

/**
 * A link written in a note. [resolved] is false when no note matches its target. [resolvedPath] is
 * the note path the core resolved the target to, or null when none matches.
 */
data class VaultLink(
    val from: String,
    val target: String,
    val heading: String?,
    val alias: String?,
    val resolved: Boolean,
    val resolvedPath: String?,
)

/** The links out of one note and the links into it. */
data class VaultLinks(
    val outgoing: List<VaultLink>,
    val incoming: List<VaultLink>,
)

/** A link whose target no note matches. [from] is the note that holds the link. */
data class UnresolvedLink(
    val from: String,
    val target: String,
)

/** A note the core skipped because its frontmatter or its text is not usable. */
data class InvalidNote(
    val path: String,
    val reason: String,
)

/** The problems the core found in the vault, one list per check. */
data class VaultLint(
    val orphans: List<String>,
    val unresolved: List<UnresolvedLink>,
    val invalid: List<InvalidNote>,
)

/** What the vault screens need from the Rust core. Calls block, so run them off the main thread. */
interface VaultGateway {
    /** Notes matching [query] by title, description, tags, or text, at most [limit]. */
    fun search(
        query: String,
        limit: Int,
    ): List<VaultNote>

    /** Every note in the vault. The core lists the index and the log too, when they exist. */
    fun list(): List<VaultNote>

    /** The note at the relative [path]. Fails with an invalid note problem when it cannot parse. */
    fun read(path: String): VaultNote

    /** The whole text of the file at [path], even when the note cannot parse. */
    fun readRaw(path: String): String

    /** Writes [source] as the whole note at [path], creating it when it does not exist. */
    fun write(
        path: String,
        source: String,
    ): VaultNote

    /** Adds [text] to the end of the note at [path]. */
    fun append(
        path: String,
        text: String,
    ): VaultNote

    /** The links out of and into the note at [path]. */
    fun links(path: String): VaultLinks

    /** The vault checks: orphan notes, unresolved links, and invalid notes. */
    fun lint(): VaultLint

    /** The neighborhood of [start] as text, [depth] links deep, capped at [tokenBudget] bytes. */
    fun map(
        start: String,
        depth: Int,
        tokenBudget: Int,
    ): String
}

/** The real gateway over the UniFFI [VaultRuntime]. Core errors leave as [AreaFailure]. */
class CoreVaultGateway(
    private val lazyRuntime: Lazy<VaultRuntime>,
) : VaultGateway {
    private val runtime: VaultRuntime by lazyRuntime

    override fun search(
        query: String,
        limit: Int,
    ): List<VaultNote> = guard { runtime.search(query, limit.toUInt()).map { it.toNote() } }

    override fun list(): List<VaultNote> = guard { runtime.listNotes().map { it.toNote() } }

    override fun read(path: String): VaultNote = guard { runtime.read(path).toNote() }

    override fun readRaw(path: String): String = guard { runtime.readRaw(path) }

    override fun write(
        path: String,
        source: String,
    ): VaultNote = guard { runtime.write(path, source).toNote() }

    override fun append(
        path: String,
        text: String,
    ): VaultNote = guard { runtime.append(path, text).toNote() }

    override fun links(path: String): VaultLinks =
        guard {
            runtime.links(path).let { view ->
                VaultLinks(
                    outgoing = view.outgoing.map { it.toLink() },
                    incoming = view.incoming.map { it.toLink() },
                )
            }
        }

    override fun lint(): VaultLint =
        guard {
            runtime.lint().let { view ->
                VaultLint(
                    orphans = view.orphans,
                    unresolved = view.unresolved.map { UnresolvedLink(it.from, it.target) },
                    invalid = view.invalid.map { InvalidNote(it.path, it.reason) },
                )
            }
        }

    override fun map(
        start: String,
        depth: Int,
        tokenBudget: Int,
    ): String = guard { runtime.map(start, depth.toUInt(), tokenBudget.toUInt()) }

    private fun VaultNoteView.toNote() =
        VaultNote(
            path = path,
            title = title,
            description = description,
            noteType = noteType,
            tags = tags,
            aliases = aliases,
            updated = updated,
            headings = headings,
            source = source,
        )

    private fun VaultLinkView.toLink() =
        VaultLink(
            from = from,
            target = target,
            heading = heading,
            alias = alias,
            resolved = resolved,
            resolvedPath = resolvedPath,
        )

    private inline fun <T> guard(block: () -> T): T =
        try {
            block()
        } catch (failure: VaultRuntimeException) {
            throw AreaFailure(failure.problem(), failure)
        }
}
