package app.tether.memory

import java.io.File
import java.io.IOException
import java.nio.file.Files

private const val LEGACY_FOLDER = "vault"
private const val MEMORY_FOLDER = "memory"
private const val MARKDOWN_SUFFIX = ".md"
private const val KEPT_COPY_SUFFIX = ".from-old-vault.md"

/**
 * Moves the notes of the old vault folder, `<filesDir>/vault`, into the vault the agent uses,
 * `<filesDir>/memory/vault`. The move is safe to run again: a folder that is already gone does
 * nothing. A file is removed from the old folder only after its copy has the same bytes. A file
 * that differs from the one already in the new folder is never overwritten: a Markdown file is
 * kept as `<name>.from-old-vault.md`, and any other file stays where it is. A file that cannot be
 * copied also stays where it is.
 */
fun migrateLegacyVault(filesDir: File) {
    val legacy = filesDir.resolve(LEGACY_FOLDER)
    if (!legacy.isDirectory || isSymlink(legacy)) return
    val target = filesDir.resolve(MEMORY_FOLDER).resolve(LEGACY_FOLDER)
    migrateFolder(legacy, target)
    if (legacy.isDirectory && !isSymlink(legacy) && legacy.list().isNullOrEmpty()) {
        legacy.delete()
    }
}

private fun migrateFolder(
    source: File,
    target: File,
) {
    source.listFiles().orEmpty().forEach { entry ->
        when {
            isSymlink(entry) -> Unit
            entry.isDirectory -> {
                migrateFolder(entry, target.resolve(entry.name))
                if (entry.list().isNullOrEmpty()) entry.delete()
            }
            entry.isFile -> migrateFile(entry, target.resolve(entry.name))
        }
    }
}

private fun migrateFile(
    source: File,
    target: File,
) {
    try {
        when {
            !target.exists() -> copyThenRemove(source, target)
            sameBytes(source, target) -> source.delete()
            target.name.endsWith(MARKDOWN_SUFFIX) -> keepMarkdownCopy(source, target)
            else -> Unit
        }
    } catch (_: IOException) {
        // The old file stays where it is, so nothing is lost.
    }
}

private fun keepMarkdownCopy(
    source: File,
    target: File,
) {
    val kept = File(target.parentFile, target.name.removeSuffix(MARKDOWN_SUFFIX) + KEPT_COPY_SUFFIX)
    when {
        !kept.exists() -> copyThenRemove(source, kept)
        sameBytes(source, kept) -> source.delete()
        else -> Unit
    }
}

/** Copies [source] to [target], checks the bytes, and removes [source]. A failed copy is undone. */
private fun copyThenRemove(
    source: File,
    target: File,
) {
    target.parentFile?.mkdirs()
    try {
        Files.copy(source.toPath(), target.toPath())
        if (!sameBytes(source, target)) throw IOException("The copy does not match the original.")
    } catch (failure: IOException) {
        target.delete()
        throw failure
    }
    source.delete()
}

private fun sameBytes(
    first: File,
    second: File,
): Boolean = second.isFile && first.readBytes().contentEquals(second.readBytes())

private fun isSymlink(file: File): Boolean = Files.isSymbolicLink(file.toPath())
