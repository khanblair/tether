package app.tether.memory

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import app.tether.core.generated.VaultFolderPlatform
import app.tether.core.generated.VaultFolderPlatformException
import java.io.IOException

/** A relative path split into its folder names and its file name. */
data class FolderPath(
    val folders: List<String>,
    val name: String,
)

/**
 * Splits a relative path such as `notes/auth.md` into folders and a file name. Returns null for an
 * empty path, an absolute path, or a path with an empty, `.`, or `..` part.
 */
fun splitFolderPath(path: String): FolderPath? {
    val parts = path.split("/")
    val valid =
        path.isNotEmpty() &&
            !path.startsWith("/") &&
            parts.none { it.isEmpty() || it == "." || it == ".." }
    return if (valid) FolderPath(folders = parts.dropLast(1), name = parts.last()) else null
}

/** A file or folder inside the shared folder. */
private data class FolderChild(
    val documentId: String,
    val name: String,
    val isFolder: Boolean,
)

/**
 * The shared folder the user picked, read and written through [DocumentsContract]. Every failure
 * leaves as [VaultFolderPlatformException.Failed], because the core only understands that error.
 */
class SafVaultFolder(
    private val resolver: ContentResolver,
    private val treeUri: Uri,
) : VaultFolderPlatform {
    private val rootId: String by lazy { DocumentsContract.getTreeDocumentId(treeUri) }

    override fun list(): List<String> =
        folderFailing {
            val found = mutableListOf<String>()
            collectMarkdown(rootId, prefix = "", found = found)
            found
        }

    override fun read(path: String): ByteArray? =
        folderFailing {
            val parts = requireParts(path)
            val parentId = folderIdFor(parts.folders)
            val file =
                parentId
                    ?.let { childNamed(it, parts.name) }
                    ?.takeIf { !it.isFolder }
            file?.let { readBytes(it.documentId) }
        }

    override fun write(
        path: String,
        bytes: ByteArray,
    ) = folderFailing {
        val parts = requireParts(path)
        val parentId = ensureFolders(parts.folders)
        val existing = childNamed(parentId, parts.name)?.takeIf { !it.isFolder }
        val target =
            existing?.let { DocumentsContract.buildDocumentUriUsingTree(treeUri, it.documentId) }
                ?: createFile(parentId, parts.name)
        val output =
            resolver.openOutputStream(target, "wt") ?: throw VaultFolderPlatformException.Failed()
        output.use { it.write(bytes) }
    }

    /** Adds the Markdown files under [folderId] to [found], skipping hidden names. */
    private fun collectMarkdown(
        folderId: String,
        prefix: String,
        found: MutableList<String>,
    ) {
        for (child in children(folderId)) {
            if (child.name.startsWith(".")) continue
            val path = prefix + child.name
            when {
                child.isFolder -> collectMarkdown(child.documentId, "$path/", found)
                child.name.endsWith(".md") -> found.add(path)
            }
        }
    }

    private fun requireParts(path: String): FolderPath =
        splitFolderPath(path) ?: throw VaultFolderPlatformException.Failed()

    /** The document id of the folder at [folders], or null when one of them is missing. */
    private fun folderIdFor(folders: List<String>): String? =
        folders.fold<String, String?>(rootId) { parentId, name ->
            parentId
                ?.let { childNamed(it, name) }
                ?.takeIf { it.isFolder }
                ?.documentId
        }

    /** The document id of the folder at [folders], creating each missing folder. */
    private fun ensureFolders(folders: List<String>): String =
        folders.fold(rootId) { parentId, name ->
            childNamed(parentId, name)?.takeIf { it.isFolder }?.documentId
                ?: createFolder(parentId, name)
        }

    private fun childNamed(
        folderId: String,
        name: String,
    ): FolderChild? = children(folderId).firstOrNull { it.name == name }

    private fun children(folderId: String): List<FolderChild> {
        val uri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, folderId)
        val columns =
            arrayOf(
                Document.COLUMN_DOCUMENT_ID,
                Document.COLUMN_DISPLAY_NAME,
                Document.COLUMN_MIME_TYPE,
            )
        val cursor =
            resolver.query(uri, columns, null, null, null)
                ?: throw VaultFolderPlatformException.Failed()
        return cursor.use { rows ->
            val result = mutableListOf<FolderChild>()
            while (rows.moveToNext()) {
                result.add(
                    FolderChild(
                        documentId = rows.getString(0),
                        name = rows.getString(1).orEmpty(),
                        isFolder = rows.getString(2) == Document.MIME_TYPE_DIR,
                    ),
                )
            }
            result
        }
    }

    private fun readBytes(documentId: String): ByteArray {
        val uri = DocumentsContract.buildDocumentUriUsingTree(treeUri, documentId)
        val input = resolver.openInputStream(uri) ?: throw VaultFolderPlatformException.Failed()
        return input.use { it.readBytes() }
    }

    private fun createFolder(
        parentId: String,
        name: String,
    ): String {
        val parent = DocumentsContract.buildDocumentUriUsingTree(treeUri, parentId)
        val created =
            DocumentsContract.createDocument(resolver, parent, Document.MIME_TYPE_DIR, name)
                ?: throw VaultFolderPlatformException.Failed()
        return DocumentsContract.getDocumentId(created)
    }

    private fun createFile(
        parentId: String,
        name: String,
    ): Uri {
        val parent = DocumentsContract.buildDocumentUriUsingTree(treeUri, parentId)
        return DocumentsContract.createDocument(resolver, parent, MARKDOWN_MIME, name)
            ?: throw VaultFolderPlatformException.Failed()
    }

    companion object {
        /** The display name of the folder at [tree], or null when the provider has none. */
        fun displayName(
            resolver: ContentResolver,
            tree: Uri,
        ): String? {
            val folder =
                DocumentsContract.buildDocumentUriUsingTree(
                    tree,
                    DocumentsContract.getTreeDocumentId(tree),
                )
            val cursor =
                resolver.query(folder, arrayOf(Document.COLUMN_DISPLAY_NAME), null, null, null)
            return cursor?.use { rows -> if (rows.moveToFirst()) rows.getString(0) else null }
        }

        private const val MARKDOWN_MIME = "text/markdown"
    }
}

/**
 * Runs [block] and turns the Android and I/O failures it can raise into
 * [VaultFolderPlatformException.Failed]. A `Failed` from inside [block] passes through unchanged.
 * The core only understands `Failed`, so the cause is not passed on.
 */
private inline fun <T> folderFailing(block: () -> T): T =
    try {
        block()
    } catch (ignoredIo: IOException) {
        throw VaultFolderPlatformException.Failed()
    } catch (ignoredSecurity: SecurityException) {
        throw VaultFolderPlatformException.Failed()
    } catch (ignoredArgument: IllegalArgumentException) {
        throw VaultFolderPlatformException.Failed()
    } catch (ignoredState: IllegalStateException) {
        throw VaultFolderPlatformException.Failed()
    }
