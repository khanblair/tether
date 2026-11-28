package app.tether.memory

import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.net.Uri
import android.provider.DocumentsContract
import androidx.core.content.edit
import androidx.core.net.toUri
import app.tether.core.generated.ImportMode
import app.tether.core.generated.VaultRuntime
import app.tether.core.generated.VaultRuntimeException
import java.io.File
import java.io.IOException
import java.util.UUID

/** A picked document as text, so view models never touch Android types. */
@JvmInline
value class VaultUri(
    val raw: String,
)

/** Converts a picker result to a [VaultUri]. */
fun Uri.toVaultUri(): VaultUri = VaultUri(toString())

/** Why a vault export, import, or sync failed, in the terms the screen explains. */
enum class VaultSyncProblem {
    /** The files on this phone could not be read or written. */
    Unavailable,

    /** The zip is not a vault export, or a note in it cannot be read. */
    InvalidArchive,

    /** The vault already has notes, so the zip cannot replace it. */
    VaultNotEmpty,

    /** The shared folder is missing, or Tether lost access to it. */
    FolderUnavailable,

    /** The action was stopped before it finished. */
    Cancelled,
}

/** What an import did. [conflicts] is a count: the core does not name the conflict copies. */
data class ImportSummary(
    val imported: Int,
    val skipped: Int,
    val conflicts: Int,
    val rejected: List<String>,
)

/** What a sync did: the paths copied each way, the conflicts, and the rejected paths. */
data class SyncSummary(
    val copiedToPrivate: List<String>,
    val copiedToShared: List<String>,
    val conflicts: List<String>,
    val rejected: List<String>,
)

/** A failed vault export, import, or sync. [problem] says which message to show. */
class VaultSyncFailure(
    val problem: VaultSyncProblem,
    cause: Throwable? = null,
) : Exception(cause)

/**
 * What the export and sync screen needs from the Rust core and the picked folder. Every call
 * blocks, so run them off the main thread.
 */
interface VaultSyncGateway {
    /** Writes the vault as a zip to [destination]. */
    fun exportTo(destination: VaultUri)

    /** Merges the zip at [source] into the vault. Existing notes are kept. */
    fun importFrom(
        source: VaultUri,
        mode: ImportMode,
    ): ImportSummary

    /** Copies notes both ways with the folder at [tree]. */
    fun syncWith(tree: VaultUri): SyncSummary

    /** The saved folder, or null when none is saved or Tether lost access to it. */
    fun savedFolder(): VaultUri?

    /** Saves [tree] as the sync folder and keeps access to it after a restart. */
    fun saveFolder(tree: VaultUri)

    /** Forgets the saved folder and gives back its access. */
    fun clearFolder()

    /** The display name of the folder at [tree], or null when it cannot be read. */
    fun folderName(tree: VaultUri): String?
}

/**
 * The real gateway over the UniFFI [VaultRuntime]. The core reads and writes plain file paths, so
 * the zip is copied through the cache folder. Each failure leaves as a [VaultSyncFailure].
 */
class CoreVaultSyncGateway(
    private val lazyRuntime: Lazy<VaultRuntime>,
    private val resolver: ContentResolver,
    private val cacheDir: File,
    private val prefs: SharedPreferences,
) : VaultSyncGateway {
    private val runtime: VaultRuntime by lazyRuntime

    override fun exportTo(destination: VaultUri) {
        // The core creates this file, so the path must not exist yet.
        val zip = newCacheFile(EXPORT_FOLDER)
        try {
            failing(VaultRuntimeException::toSyncProblem) {
                runtime.exportZip(zip.absolutePath)
                copyOut(zip, destination)
            }
        } finally {
            zip.delete()
        }
    }

    override fun importFrom(
        source: VaultUri,
        mode: ImportMode,
    ): ImportSummary {
        val zip = newCacheFile(IMPORT_FOLDER)
        try {
            return failing(VaultRuntimeException::toSyncProblem) {
                copyIn(source, zip)
                val report = runtime.importZip(zip.absolutePath, mode)
                ImportSummary(
                    imported = report.imported.toInt(),
                    skipped = report.skipped.toInt(),
                    conflicts = report.conflicts.toInt(),
                    rejected = report.rejected,
                )
            }
        } finally {
            zip.delete()
        }
    }

    override fun syncWith(tree: VaultUri): SyncSummary =
        failing(VaultRuntimeException::folderProblem) {
            val folder = SafVaultFolder(resolver, tree.raw.toUri())
            val report = runtime.syncWithPlatform(folder)
            SyncSummary(
                copiedToPrivate = report.copiedToPrivate,
                copiedToShared = report.copiedToShared,
                conflicts = report.conflicts,
                rejected = report.rejected,
            )
        }

    override fun savedFolder(): VaultUri? {
        val raw = prefs.getString(KEY_FOLDER, null) ?: return null
        // A query fails when the access given to the folder has been lost.
        return raw.takeIf { canRead(it.toUri()) }?.let { VaultUri(it) }
    }

    override fun saveFolder(tree: VaultUri) {
        try {
            resolver.takePersistableUriPermission(tree.raw.toUri(), ACCESS_FLAGS)
        } catch (denied: SecurityException) {
            throw VaultSyncFailure(VaultSyncProblem.FolderUnavailable, denied)
        }
        prefs.edit { putString(KEY_FOLDER, tree.raw) }
    }

    override fun clearFolder() {
        prefs.getString(KEY_FOLDER, null)?.let { raw ->
            runCatching { resolver.releasePersistableUriPermission(raw.toUri(), ACCESS_FLAGS) }
        }
        prefs.edit { remove(KEY_FOLDER) }
    }

    override fun folderName(tree: VaultUri): String? =
        runCatching { SafVaultFolder.displayName(resolver, tree.raw.toUri()) }.getOrNull()

    private fun canRead(uri: Uri): Boolean =
        runCatching {
            val folder =
                DocumentsContract.buildDocumentUriUsingTree(
                    uri,
                    DocumentsContract.getTreeDocumentId(uri),
                )
            val columns = arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID)
            resolver.query(folder, columns, null, null, null)?.use { true } == true
        }.getOrDefault(false)

    private fun copyIn(
        source: VaultUri,
        target: File,
    ) {
        val input =
            resolver.openInputStream(source.raw.toUri())
                ?: throw IOException("The provider returned no stream.")
        input.use { from -> target.outputStream().use { from.copyTo(it) } }
    }

    private fun copyOut(
        zip: File,
        destination: VaultUri,
    ) {
        val output =
            resolver.openOutputStream(destination.raw.toUri(), "w")
                ?: throw IOException("The provider returned no stream.")
        output.use { to -> zip.inputStream().use { it.copyTo(to) } }
    }

    private fun newCacheFile(folder: String): File {
        val directory = File(cacheDir, folder).apply { mkdirs() }
        return File(directory, "${UUID.randomUUID()}.zip")
    }

    private companion object {
        const val EXPORT_FOLDER = "vault-export"
        const val IMPORT_FOLDER = "vault-import"
        const val KEY_FOLDER = "folder"
        const val ACCESS_FLAGS =
            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
    }
}

/**
 * Runs [block] and turns every failure into a [VaultSyncFailure]. Core errors go through [map].
 * I/O and permission errors count as unavailable.
 */
private inline fun <T> failing(
    map: (VaultRuntimeException) -> VaultSyncProblem,
    block: () -> T,
): T =
    try {
        block()
    } catch (failure: VaultRuntimeException) {
        throw VaultSyncFailure(map(failure), failure)
    } catch (failure: IOException) {
        throw VaultSyncFailure(VaultSyncProblem.Unavailable, failure)
    } catch (failure: SecurityException) {
        throw VaultSyncFailure(VaultSyncProblem.Unavailable, failure)
    }

/** The problem a core error means for an export or an import. */
internal fun VaultRuntimeException.toSyncProblem(): VaultSyncProblem =
    when (this) {
        is VaultRuntimeException.Archive,
        is VaultRuntimeException.InvalidNote,
        -> VaultSyncProblem.InvalidArchive
        is VaultRuntimeException.VaultNotEmpty -> VaultSyncProblem.VaultNotEmpty
        is VaultRuntimeException.Cancelled -> VaultSyncProblem.Cancelled
        is VaultRuntimeException.InvalidPath,
        is VaultRuntimeException.NotFound,
        is VaultRuntimeException.OverCap,
        is VaultRuntimeException.AppendOnly,
        is VaultRuntimeException.UnsafeContent,
        is VaultRuntimeException.Unavailable,
        -> VaultSyncProblem.Unavailable
    }

/** During a sync, an unavailable core error means the folder could not be used. */
internal fun VaultRuntimeException.folderProblem(): VaultSyncProblem =
    toSyncProblem().let { problem ->
        if (problem == VaultSyncProblem.Unavailable) {
            VaultSyncProblem.FolderUnavailable
        } else {
            problem
        }
    }

/** Creates the sync gateway over the vault folder `<filesDir>/memory/vault`. Nothing opens yet. */
fun createVaultSyncGateway(context: Context): VaultSyncGateway {
    val dir =
        context.filesDir
            .resolve("memory")
            .resolve("vault")
            .apply { mkdirs() }
            .absolutePath
    val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
    return CoreVaultSyncGateway(
        lazy { VaultRuntime(dir) },
        context.contentResolver,
        context.cacheDir,
        prefs,
    )
}

private const val PREFS_NAME = "vault_sync"
