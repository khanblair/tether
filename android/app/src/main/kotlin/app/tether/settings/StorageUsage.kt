package app.tether.settings

import app.tether.workspace.WorkspaceDataPaths
import java.io.File
import java.io.IOException
import java.nio.file.FileVisitResult
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.nio.file.SimpleFileVisitor
import java.nio.file.attribute.BasicFileAttributes

/** Bytes used on this phone by each kind of stored data. */
data class StorageUsage(
    val database: Long,
    val workspaces: Long,
    val checkpointBlobs: Long,
    val updateCache: Long,
    val secrets: Long = 0L,
    val memory: Long = 0L,
    val skills: Long = 0L,
    val vault: Long = 0L,
    val crashReport: Long = 0L,
    val linux: Long = 0L,
    val runtimes: Long = 0L,
    val stagingCaches: Long = 0L,
) {
    /** The bytes that the app keeps for projects and sessions, excluding the update cache. */
    val appData: Long
        get() =
            database +
                workspaces +
                checkpointBlobs +
                secrets +
                memory +
                skills +
                vault +
                crashReport

    /** Every byte Tether keeps on the phone: the app data plus the rebuildable folders. */
    val total: Long
        get() = appData + linux + runtimes + updateCache + stagingCaches
}

/** The kinds of local data shown on the Data screen. */
enum class DataLocationKind {
    Projects,
    Database,
    Secrets,
    Checkpoints,
    Memory,
    Skills,
    Vault,
    CrashReport,
}

/** One read-only local data location with its path and size. */
data class DataLocation(
    val kind: DataLocationKind,
    val path: String,
    val size: Long,
)

/** Builds the fixed-order data list used by Settings and tested without Android UI classes. */
fun dataLocations(
    paths: WorkspaceDataPaths,
    usage: StorageUsage,
): List<DataLocation> =
    listOf(
        DataLocation(DataLocationKind.Projects, paths.projects, usage.workspaces),
        DataLocation(DataLocationKind.Database, paths.database, usage.database),
        DataLocation(DataLocationKind.Secrets, paths.secrets, usage.secrets),
        DataLocation(DataLocationKind.Checkpoints, paths.checkpoints, usage.checkpointBlobs),
        DataLocation(DataLocationKind.Memory, paths.memory, usage.memory),
        DataLocation(DataLocationKind.Skills, paths.skills, usage.skills),
        DataLocation(DataLocationKind.Vault, paths.vault, usage.vault),
        DataLocation(DataLocationKind.CrashReport, paths.crashReport, usage.crashReport),
    )

/** What a cache clear removed. [failed] is true when a file stayed behind. */
data class CacheClearResult(
    val freedBytes: Long,
    val failed: Boolean,
)

/**
 * Reads the storage sizes and clears the caches. Calls touch the disk, so run them off the main
 * thread.
 */
interface StorageSource {
    /** The current sizes. */
    fun usage(): StorageUsage

    /** The paths shown with the data rows. */
    fun paths(): WorkspaceDataPaths = WorkspaceDataPaths()

    /**
     * Deletes what is in the update cache. The folder itself stays, since the updater uses its
     * path. False when a file stayed.
     */
    fun clearUpdateCache(): Boolean

    /**
     * Empties the update cache and the staging caches. The folders stay.
     * [CacheClearResult.freedBytes] is the size before the clear minus the size left. Sources
     * that cannot measure the bytes report 0 here.
     */
    fun clearCaches(): CacheClearResult
}

/**
 * The real source over the app's files. The database counts with its write-ahead log and shared
 * memory. Folders are walked and cleared without following symbolic links.
 *
 * [memory] is the notes folder and may contain [vault]; the vault is counted once, under the vault.
 */
class FileStorageSource(
    private val databaseFile: File,
    private val workspaces: File,
    private val checkpointBlobs: File,
    private val updateCache: File,
    private val workspaceRoot: (() -> File)? = null,
    private val secrets: File? = null,
    private val memory: File? = null,
    private val skills: File? = null,
    private val vault: File? = null,
    private val crashReport: File? = null,
    private val linux: File? = null,
    private val runtimes: File? = null,
    private val stagingCaches: List<File> = emptyList(),
) : StorageSource {
    override fun usage(): StorageUsage =
        StorageUsage(
            database = DATABASE_SUFFIXES.sumOf { directorySize(File(databaseFile.path + it)) },
            workspaces = directorySize(workspaceRoot?.invoke() ?: workspaces),
            checkpointBlobs = directorySize(checkpointBlobs),
            updateCache = directorySize(updateCache),
            secrets = optionalDirectorySize(secrets),
            memory = memoryNotesSize(),
            skills = optionalDirectorySize(skills),
            vault = optionalDirectorySize(vault),
            crashReport = optionalDirectorySize(crashReport),
            linux = optionalDirectorySize(linux),
            runtimes = optionalDirectorySize(runtimes),
            stagingCaches = stagingCaches.sumOf(::directorySize),
        )

    override fun paths(): WorkspaceDataPaths =
        WorkspaceDataPaths(
            projects = (workspaceRoot?.invoke() ?: workspaces).absolutePath,
            database = databaseFile.absolutePath,
            secrets = secrets?.absolutePath.orEmpty(),
            checkpoints = checkpointBlobs.absolutePath,
            memory = memory?.absolutePath.orEmpty(),
            skills = skills?.absolutePath.orEmpty(),
            vault = vault?.absolutePath.orEmpty(),
            crashReport = crashReport?.absolutePath.orEmpty(),
        )

    override fun clearUpdateCache(): Boolean = clearContents(updateCache)

    override fun clearCaches(): CacheClearResult {
        val folders = listOf(updateCache) + stagingCaches
        val before = folders.sumOf(::directorySize)
        val updateCleared = clearUpdateCache()
        val stagingCleared = stagingCaches.map(::clearContents)
        val after = folders.sumOf(::directorySize)
        return CacheClearResult(
            freedBytes = (before - after).coerceAtLeast(0L),
            failed = !updateCleared || stagingCleared.any { !it },
        )
    }

    /** The notes folder without the vault. The vault is counted once, under the vault. */
    private fun memoryNotesSize(): Long {
        val notes = memory ?: return 0L
        val vaultInside =
            vault?.takeIf { it.toPath().normalize().startsWith(notes.toPath().normalize()) }
        val vaultBytes = vaultInside?.let(::directorySize) ?: 0L
        return (directorySize(notes) - vaultBytes).coerceAtLeast(0L)
    }

    private companion object {
        val DATABASE_SUFFIXES = listOf("", "-wal", "-shm")
    }
}

/**
 * The bytes of the regular files under [file], without following symbolic links. A link counts as
 * 0 bytes and its target is never read. A missing path is 0.
 */
fun directorySize(file: File): Long {
    var bytes = 0L
    Files.walkFileTree(
        file.toPath(),
        object : SimpleFileVisitor<Path>() {
            override fun visitFile(
                path: Path,
                attrs: BasicFileAttributes,
            ): FileVisitResult {
                if (attrs.isRegularFile) bytes += attrs.size()
                return FileVisitResult.CONTINUE
            }

            override fun visitFileFailed(
                path: Path,
                exc: IOException,
            ): FileVisitResult = FileVisitResult.CONTINUE
        },
    )
    return bytes
}

private fun optionalDirectorySize(file: File?): Long = file?.let(::directorySize) ?: 0L

/**
 * Deletes everything inside [folder] and keeps the folder. Symbolic links are removed as links and
 * never followed, so a link cannot reach files outside the folder. False when anything stayed.
 */
internal fun clearContents(folder: File): Boolean {
    val path = folder.toPath()
    if (Files.isSymbolicLink(path)) return false
    return folder
        .listFiles()
        .orEmpty()
        .map { deleteTreeWithoutFollowing(it.toPath()) }
        .all { it }
}

@Suppress("SwallowedException")
private fun deleteTreeWithoutFollowing(root: Path): Boolean =
    try {
        Files.walkFileTree(
            root,
            object : SimpleFileVisitor<Path>() {
                override fun visitFile(
                    path: Path,
                    attrs: BasicFileAttributes,
                ): FileVisitResult {
                    Files.delete(path)
                    return FileVisitResult.CONTINUE
                }

                override fun postVisitDirectory(
                    dir: Path,
                    exc: IOException?,
                ): FileVisitResult {
                    if (exc != null) throw exc
                    Files.delete(dir)
                    return FileVisitResult.CONTINUE
                }
            },
        )
        !Files.exists(root, LinkOption.NOFOLLOW_LINKS)
    } catch (error: IOException) {
        false
    }
