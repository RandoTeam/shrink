package dev.randoteam.shrink.data.output

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import dev.randoteam.shrink.CoreBridge
import java.io.File
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/**
 * Публикация в SAF-дерево (шаг 33): вложенные папки через DocumentsContract, запись во
 * временный `.shrink-part-<имя>`, затем rename; при любой ошибке частичный документ удаляется.
 */
object SafSink {
    private const val MAX_SCAN_NODES = 5000
    private const val MAX_SCAN_DEPTH = 12

    fun hasPersistablePermission(context: Context, treeUri: Uri): Boolean = try {
        context.contentResolver.persistedUriPermissions.any {
            it.uri == treeUri && it.isReadPermission && it.isWritePermission
        }
    } catch (_: Exception) {
        false
    }

    private fun rootDocUri(treeUri: Uri): Uri =
        DocumentsContract.buildDocumentUriUsingTree(treeUri, DocumentsContract.getTreeDocumentId(treeUri))

    /** Проверка доступности корня SAF-дерева; null — ок, иначе текст ошибки. */
    fun probeTree(context: Context, treeUri: Uri): String? = try {
        val cursor = context.contentResolver.query(
            rootDocUri(treeUri),
            arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID),
            null, null, null,
        )
        val ok = cursor?.use { it.moveToFirst() } ?: false
        if (ok) null else AppText.str(R.string.l10n_0088)
    } catch (e: Exception) {
        AppText.str(R.string.l10n_0089, e.message ?: e.javaClass.simpleName)
    }

    private data class Child(val docId: String, val name: String, val mime: String)

    private fun listChildren(context: Context, treeUri: Uri, parentDocId: String): List<Child> {
        val uri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, parentDocId)
        val out = mutableListOf<Child>()
        context.contentResolver.query(
            uri,
            arrayOf(
                DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                DocumentsContract.Document.COLUMN_MIME_TYPE,
            ),
            null, null, null,
        )?.use { c ->
            while (c.moveToNext()) {
                val id = c.getString(0) ?: continue
                val name = c.getString(1) ?: ""
                val mime = c.getString(2) ?: ""
                out += Child(id, name, mime)
            }
        }
        return out
    }

    /** Существующие относительные пути файлов в SAF-дереве (для Rust existing_paths). */
    fun listExistingPaths(context: Context, treeUri: Uri): List<String> {
        val rootId = DocumentsContract.getTreeDocumentId(treeUri)
        val out = LinkedHashSet<String>()
        val queue = ArrayDeque<Pair<String, String>>()
        val visited = HashSet<String>()
        queue += rootId to ""
        visited += rootId
        var seenNodes = 0
        while (queue.isNotEmpty() && seenNodes < MAX_SCAN_NODES) {
            val (docId, prefix) = queue.removeFirst()
            val depth = if (prefix.isEmpty()) 0 else prefix.count { it == '/' } + 1
            if (depth > MAX_SCAN_DEPTH) continue
            val children = try { listChildren(context, treeUri, docId) } catch (_: Exception) { continue }
            for (child in children) {
                if (++seenNodes > MAX_SCAN_NODES) break
                val safeName = child.name.replace('/', '_')
                val rel = if (prefix.isEmpty()) safeName else "$prefix/$safeName"
                if (child.mime == DocumentsContract.Document.MIME_TYPE_DIR) {
                    if (visited.add(child.docId)) queue += child.docId to rel
                } else {
                    out += rel
                }
            }
        }
        return out.toList()
    }

    private fun ensureFolder(context: Context, treeUri: Uri, parentDocId: String, segment: String): String? {
        val wanted = Naming.sanitizeSegment(segment)
        val children = try { listChildren(context, treeUri, parentDocId) } catch (_: Exception) { return null }
        children.firstOrNull { it.mime == DocumentsContract.Document.MIME_TYPE_DIR && it.name == wanted }?.let { return it.docId }
        val parentUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, parentDocId)
        val created = try {
            DocumentsContract.createDocument(context.contentResolver, parentUri, DocumentsContract.Document.MIME_TYPE_DIR, wanted)
        } catch (_: Exception) {
            null
        } ?: return null
        return DocumentsContract.getDocumentId(created)
    }

    fun publish(
        context: Context,
        treeUri: Uri,
        output: File,
        row: CoreBridge.LayoutRow,
        mime: String,
    ): Uri? {
        val resolver = context.contentResolver
        var parentId = DocumentsContract.getTreeDocumentId(treeUri)
        for (segment in row.targetFolder.split('/').filter { it.isNotBlank() }) {
            parentId = ensureFolder(context, treeUri, parentId, segment) ?: return null
        }
        val parentUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, parentId)
        val finalName = Naming.sanitizeSegment(row.fileName)
        val stagingName = ".shrink-part-$finalName"
        // Удаляем возможный старый staging с тем же именем.
        try {
            listChildren(context, treeUri, parentId)
                .filter { it.name == stagingName }
                .forEach { child -> runCatching {
                    DocumentsContract.deleteDocument(resolver, DocumentsContract.buildDocumentUriUsingTree(treeUri, child.docId))
                } }
        } catch (_: Exception) {
        }
        var staged: Uri? = null
        return try {
            staged = DocumentsContract.createDocument(resolver, parentUri, mime, stagingName)
                ?: return null
            resolver.openOutputStream(staged, "w")?.use { out ->
                output.inputStream().use { it.copyTo(out) }
                out.flush()
            } ?: throw IllegalStateException(AppText.str(R.string.l10n_0090))
            val renamed = DocumentsContract.renameDocument(resolver, staged, finalName)
                ?: throw IllegalStateException(AppText.str(R.string.l10n_0091))
            // Если провайдер вернул другой документ, staging уже переименован; чистим только при ошибке.
            staged = null
            renamed
        } catch (_: Exception) {
            staged?.let { uri -> runCatching { DocumentsContract.deleteDocument(resolver, uri) } }
            null
        }
    }
}
