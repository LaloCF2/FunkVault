package com.lalocf.funkvault

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.util.Base64
import java.io.File
import java.io.FileNotFoundException
import java.io.FileOutputStream

/**
 * Acceso a la carpeta de un juego (FNF oficial) con el selector de carpetas del sistema.
 *
 * Sirve de dos formas:
 *  1. El "Data Folder" que publica el propio juego (su DocumentsProvider). Es lo que sale
 *     en el menú ≡ del selector como «FNF · Data Folder». Es la forma que jala en Android 13/14+.
 *  2. Android/data/<paquete> del almacenamiento (Android 11/12, si el sistema lo deja).
 *
 * Las rutas ("rel") siempre son relativas a la carpeta del paquete, por ejemplo
 * "files/mods/MiMod/_polymod_meta.json". Si el Data Folder del juego ya empieza en "files",
 * se quita ese "files/" solito.
 */
object Saf {
    const val AUTH = "com.android.externalstorage.documents"
    private const val PREFS = "fv_saf"

    fun baseId(pkg: String) = "primary:Android/data/$pkg"

    // ---------- Proveedor del juego ----------

    /** Autoridad del DocumentsProvider que trae el juego (null si no trae). */
    fun providerAuthority(ctx: Context, pkg: String): String? {
        try {
            val list = ctx.packageManager.queryIntentContentProviders(Intent(DocumentsContract.PROVIDER_INTERFACE), 0)
            list.firstOrNull { it.providerInfo?.packageName == pkg }?.providerInfo?.authority?.let {
                return it.split(';').first()
            }
        } catch (e: Exception) { }
        return null
    }

    private fun rootDocId(ctx: Context, auth: String): String? = try {
        ctx.contentResolver.query(
            DocumentsContract.buildRootsUri(auth),
            arrayOf(DocumentsContract.Root.COLUMN_DOCUMENT_ID),
            null, null, null
        )?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
    } catch (e: Exception) {
        null
    }

    /** Dónde se abre el selector: en el Data Folder del juego si lo trae; si no, en Android/data/<paquete>. */
    fun initialUri(ctx: Context, pkg: String): Uri {
        providerAuthority(ctx, pkg)?.let { auth ->
            rootDocId(ctx, auth)?.let { return DocumentsContract.buildDocumentUri(auth, it) }
        }
        return DocumentsContract.buildDocumentUri(AUTH, baseId(pkg))
    }

    // ---------- Árbol con permiso ----------

    private class Tree(val uri: Uri, val ext: Boolean, val rootId: String, var strip: Boolean)

    private val trees = HashMap<String, Tree>()
    /** "$pkg|ruta" → id del documento (para no recorrer carpetas a cada rato). */
    private val ids = HashMap<String, String>()

    private fun coversExternal(uri: Uri, pkg: String): Boolean {
        val id = try { DocumentsContract.getTreeDocumentId(uri) } catch (e: Exception) { return false }
        val want = baseId(pkg)
        return uri.authority == AUTH && (id == want || want.startsWith("$id/") || id == "primary:")
    }

    private fun persisted(ctx: Context): List<Uri> =
        ctx.contentResolver.persistedUriPermissions.filter { it.isReadPermission && it.isWritePermission }.map { it.uri }

    private fun treeUri(ctx: Context, pkg: String): Uri? {
        val perms = persisted(ctx)
        val saved = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(pkg, null)
        saved?.let { s -> perms.firstOrNull { it.toString() == s }?.let { return it } }
        val auth = providerAuthority(ctx, pkg)
        return perms.firstOrNull { u -> (auth != null && u.authority == auth) || coversExternal(u, pkg) }
    }

    @Synchronized
    private fun tree(ctx: Context, pkg: String): Tree? {
        val uri = treeUri(ctx, pkg) ?: run {
            trees.remove(pkg)
            return null
        }
        trees[pkg]?.let { if (it.uri == uri) return it }
        val ext = coversExternal(uri, pkg)
        val rootId = DocumentsContract.getTreeDocumentId(uri)
        val t = Tree(uri, ext, rootId, false)
        if (!ext) {
            // ¿El Data Folder empieza en la carpeta del paquete (trae "files") o ya en "files" (trae "mods")?
            val names = childNames(ctx, uri, rootId)
            t.strip = !names.any { it.equals("files", true) }
        }
        trees[pkg] = t
        ids.keys.removeAll { it.startsWith("$pkg|") }
        return t
    }

    private fun childNames(ctx: Context, tree: Uri, docId: String): List<String> = try {
        val out = ArrayList<String>()
        ctx.contentResolver.query(
            DocumentsContract.buildChildDocumentsUriUsingTree(tree, docId),
            arrayOf(Document.COLUMN_DISPLAY_NAME), null, null, null
        )?.use { c -> while (c.moveToNext()) out.add(c.getString(0) ?: "") }
        out
    } catch (e: Exception) {
        emptyList()
    }

    fun granted(ctx: Context, pkg: String) = tree(ctx, pkg) != null

    fun remember(ctx: Context, pkg: String, uri: Uri) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(pkg, uri.toString()).apply()
        synchronized(this) {
            trees.remove(pkg)
            ids.keys.removeAll { it.startsWith("$pkg|") }
        }
    }

    /**
     * ¿La carpeta que eligió sirve para este juego?
     * Sí si es Android/data/<paquete>, el Data Folder del juego, o cualquier carpeta que traiga mods/ o files/mods.
     */
    fun accepts(ctx: Context, uri: Uri, pkg: String): Boolean {
        if (coversExternal(uri, pkg)) return true
        val auth = uri.authority ?: return false
        if (auth == providerAuthority(ctx, pkg) || auth.contains(pkg)) return true
        val rootId = try { DocumentsContract.getTreeDocumentId(uri) } catch (e: Exception) { return false }
        val names = childNames(ctx, uri, rootId)
        return names.any { it.equals("mods", true) || it.equals("files", true) }
    }

    fun takePermission(ctx: Context, uri: Uri) {
        ctx.contentResolver.takePersistableUriPermission(
            uri,
            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        )
    }

    fun releasePermission(ctx: Context, uri: Uri) {
        try {
            ctx.contentResolver.releasePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            )
        } catch (e: Exception) { }
    }

    // ---------- Rutas ----------

    private fun clean(rel: String): String {
        val r = rel.trim().trim('/').replace(Regex("/+"), "/")
        if (r.split('/').any { it == ".." }) throw Exception("Ruta no válida")
        return r
    }

    private fun need(ctx: Context, pkg: String): Tree =
        tree(ctx, pkg) ?: throw Exception("Falta dar acceso a la carpeta de $pkg")

    /** Ruta dentro del árbol (quitando "files/" si el Data Folder ya empieza ahí). */
    private fun mapped(t: Tree, rel: String): String {
        val r = clean(rel)
        if (t.ext || !t.strip) return r
        return when {
            r == "files" -> ""
            r.startsWith("files/") -> r.substring(6)
            else -> r
        }
    }

    /** Id del documento de una ruta (null si no existe). */
    private fun resolve(ctx: Context, pkg: String, rel: String): String? {
        val t = need(ctx, pkg)
        if (t.ext) {
            val r = clean(rel)
            return if (r.isEmpty()) baseId(pkg) else baseId(pkg) + "/" + r
        }
        val m = mapped(t, rel)
        if (m.isEmpty()) return t.rootId
        synchronized(this) { ids["$pkg|$m"]?.let { return it } }
        var cur = t.rootId
        var acc = ""
        for (seg in m.split('/')) {
            acc = if (acc.isEmpty()) seg else "$acc/$seg"
            val hit = synchronized(this) { ids["$pkg|$acc"] }
            if (hit != null) {
                cur = hit
                continue
            }
            var found: String? = null
            var foundCi: String? = null
            try {
                ctx.contentResolver.query(
                    DocumentsContract.buildChildDocumentsUriUsingTree(t.uri, cur),
                    arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME), null, null, null
                )?.use { c ->
                    while (c.moveToNext()) {
                        val id = c.getString(0) ?: continue
                        val name = c.getString(1) ?: continue
                        val parent = acc.substringBeforeLast('/', "")
                        synchronized(this) { ids["$pkg|" + (if (parent.isEmpty()) name else "$parent/$name")] = id }
                        if (name == seg) found = id
                        else if (foundCi == null && name.equals(seg, true)) foundCi = id
                    }
                }
            } catch (e: Exception) {
                return null
            }
            cur = found ?: foundCi ?: return null
        }
        return cur
    }

    private fun forget(pkg: String) {
        synchronized(this) { ids.keys.removeAll { it.startsWith("$pkg|") } }
    }

    fun docUri(ctx: Context, pkg: String, rel: String): Uri {
        val t = need(ctx, pkg)
        val id = resolve(ctx, pkg, rel) ?: throw FileNotFoundException(rel)
        return DocumentsContract.buildDocumentUriUsingTree(t.uri, id)
    }

    class Item(val name: String, val dir: Boolean, val size: Long, val modified: Long)

    private val COLS = arrayOf(
        Document.COLUMN_DOCUMENT_ID,
        Document.COLUMN_DISPLAY_NAME,
        Document.COLUMN_MIME_TYPE,
        Document.COLUMN_SIZE,
        Document.COLUMN_LAST_MODIFIED,
    )

    fun stat(ctx: Context, pkg: String, rel: String): Item? {
        return try {
            ctx.contentResolver.query(docUri(ctx, pkg, rel), COLS, null, null, null)?.use { c ->
                if (!c.moveToFirst()) return null
                Item(
                    c.getString(1) ?: "",
                    c.getString(2) == Document.MIME_TYPE_DIR,
                    if (c.isNull(3)) 0 else c.getLong(3),
                    if (c.isNull(4)) 0 else c.getLong(4),
                )
            }
        } catch (e: Exception) {
            null
        }
    }

    fun exists(ctx: Context, pkg: String, rel: String) = stat(ctx, pkg, rel) != null

    /** Hijos de una carpeta (null si no existe). */
    fun list(ctx: Context, pkg: String, rel: String): List<Item>? {
        val t = need(ctx, pkg)
        val id = resolve(ctx, pkg, rel) ?: return null
        val base = mapped(t, rel)
        return try {
            val out = ArrayList<Item>()
            ctx.contentResolver.query(DocumentsContract.buildChildDocumentsUriUsingTree(t.uri, id), COLS, null, null, null)?.use { c ->
                while (c.moveToNext()) {
                    val name = c.getString(1) ?: ""
                    if (!t.ext) c.getString(0)?.let { cid ->
                        synchronized(this) { ids["$pkg|" + (if (base.isEmpty()) name else "$base/$name")] = cid }
                    }
                    out.add(
                        Item(
                            name,
                            c.getString(2) == Document.MIME_TYPE_DIR,
                            if (c.isNull(3)) 0 else c.getLong(3),
                            if (c.isNull(4)) 0 else c.getLong(4),
                        )
                    )
                }
            } ?: return null
            out
        } catch (e: Exception) {
            null
        }
    }

    private fun parentOf(rel: String): String = clean(rel).substringBeforeLast('/', "")
    private fun nameOf(rel: String): String = clean(rel).substringAfterLast('/')

    private fun remember(pkg: String, t: Tree, rel: String, uri: Uri?) {
        if (t.ext || uri == null) return
        try {
            val id = DocumentsContract.getDocumentId(uri)
            synchronized(this) { ids["$pkg|" + mapped(t, rel)] = id }
        } catch (e: Exception) { }
    }

    /** Crea la carpeta (y las de arriba que falten). */
    fun mkdirs(ctx: Context, pkg: String, rel: String) {
        val t = need(ctx, pkg)
        val parts = clean(rel).split('/').filter { it.isNotEmpty() }
        var cur = ""
        for (p in parts) {
            val next = if (cur.isEmpty()) p else "$cur/$p"
            val st = stat(ctx, pkg, next)
            if (st == null) {
                val made = DocumentsContract.createDocument(ctx.contentResolver, docUri(ctx, pkg, cur), Document.MIME_TYPE_DIR, p)
                    ?: throw Exception("No se pudo crear la carpeta $p")
                remember(pkg, t, next, made)
            } else if (!st.dir) {
                throw Exception("$next es un archivo, no carpeta")
            }
            cur = next
        }
    }

    /** Uri para escribir un archivo (lo crea si no existe). */
    private fun fileForWrite(ctx: Context, pkg: String, rel: String): Uri {
        val t = need(ctx, pkg)
        val st = stat(ctx, pkg, rel)
        if (st != null) {
            if (st.dir) throw Exception("${nameOf(rel)} es una carpeta")
            return docUri(ctx, pkg, rel)
        }
        val parent = parentOf(rel)
        if (parent.isNotEmpty()) mkdirs(ctx, pkg, parent)
        // octet-stream: así se respeta el nombre exacto (sin cambiar la extensión).
        val made = DocumentsContract.createDocument(ctx.contentResolver, docUri(ctx, pkg, parent), "application/octet-stream", nameOf(rel))
            ?: throw Exception("No se pudo crear ${nameOf(rel)}")
        remember(pkg, t, rel, made)
        return made
    }

    fun readBytes(ctx: Context, pkg: String, rel: String, max: Long): ByteArray? {
        return try {
            ctx.contentResolver.openInputStream(docUri(ctx, pkg, rel))?.use { inp ->
                val out = java.io.ByteArrayOutputStream()
                val buf = ByteArray(64 * 1024)
                var total = 0L
                while (true) {
                    val r = inp.read(buf)
                    if (r < 0) break
                    total += r
                    if (max > 0 && total > max) return null
                    out.write(buf, 0, r)
                }
                out.toByteArray()
            }
        } catch (e: Exception) {
            null
        }
    }

    fun writeBytes(ctx: Context, pkg: String, rel: String, data: ByteArray) {
        val uri = fileForWrite(ctx, pkg, rel)
        ctx.contentResolver.openOutputStream(uri, "wt")?.use { it.write(data) }
            ?: throw Exception("No se pudo escribir ${nameOf(rel)}")
    }

    fun delete(ctx: Context, pkg: String, rel: String): Boolean {
        if (clean(rel).isEmpty()) throw Exception("No se puede borrar la carpeta del juego")
        val uri = try { docUri(ctx, pkg, rel) } catch (e: FileNotFoundException) { return true }
        val ok = try {
            DocumentsContract.deleteDocument(ctx.contentResolver, uri)
        } catch (e: FileNotFoundException) {
            true
        }
        forget(pkg)
        return ok
    }

    fun rename(ctx: Context, pkg: String, rel: String, newName: String) {
        if (newName.isBlank() || newName.contains('/')) throw Exception("Nombre no válido")
        val parent = parentOf(rel)
        val target = (if (parent.isEmpty()) "" else "$parent/") + newName
        val onlyCase = newName != nameOf(rel) && newName.equals(nameOf(rel), ignoreCase = true)
        if (!onlyCase && newName != nameOf(rel) && exists(ctx, pkg, target)) throw Exception("Ya existe «$newName»")
        try {
            if (onlyCase) {
                val tmp = DocumentsContract.renameDocument(ctx.contentResolver, docUri(ctx, pkg, rel), newName + ".fvtmp")
                    ?: throw Exception("No se pudo renombrar")
                DocumentsContract.renameDocument(ctx.contentResolver, tmp, newName) ?: throw Exception("No se pudo renombrar")
            } else {
                DocumentsContract.renameDocument(ctx.contentResolver, docUri(ctx, pkg, rel), newName)
                    ?: throw Exception("No se pudo renombrar")
            }
        } catch (e: UnsupportedOperationException) {
            // El Data Folder del juego puede no saber renombrar: se copia y se borra.
            forget(pkg)
            copyWithin(ctx, pkg, rel, target)
            delete(ctx, pkg, rel)
        } finally {
            forget(pkg)
        }
    }

    /** Mueve rel dentro de la carpeta toDir (misma app). */
    fun move(ctx: Context, pkg: String, rel: String, toDir: String) {
        val name = nameOf(rel)
        val target = (clean(toDir).let { if (it.isEmpty()) "" else "$it/" }) + name
        if (exists(ctx, pkg, target)) throw Exception("Ya existe «$name» en el destino")
        mkdirs(ctx, pkg, toDir)
        val ok = try {
            DocumentsContract.moveDocument(
                ctx.contentResolver,
                docUri(ctx, pkg, rel),
                docUri(ctx, pkg, parentOf(rel)),
                docUri(ctx, pkg, toDir)
            ) != null
        } catch (e: Exception) {
            false
        }
        forget(pkg)
        if (!ok) {
            // Plan B: copiar y borrar.
            copyWithin(ctx, pkg, rel, target)
            delete(ctx, pkg, rel)
        }
    }

    private fun copyWithin(ctx: Context, pkg: String, from: String, to: String) {
        val st = stat(ctx, pkg, from) ?: throw Exception("No existe $from")
        if (st.dir) {
            mkdirs(ctx, pkg, to)
            for (c in list(ctx, pkg, from) ?: emptyList()) copyWithin(ctx, pkg, "$from/${c.name}", "$to/${c.name}")
        } else {
            val dst = fileForWrite(ctx, pkg, to)
            ctx.contentResolver.openInputStream(docUri(ctx, pkg, from))?.use { inp ->
                ctx.contentResolver.openOutputStream(dst, "wt")?.use { out -> inp.copyTo(out, 256 * 1024) }
            }
        }
    }

    /** Copia un archivo o carpeta del almacenamiento normal adentro (sobrescribe archivos iguales). */
    fun copyIn(ctx: Context, pkg: String, local: File, toDir: String, progress: ((Int) -> Unit)? = null): Int {
        var count = 0
        fun go(f: File, dest: String) {
            if (f.isDirectory) {
                mkdirs(ctx, pkg, dest)
                for (c in f.listFiles() ?: emptyArray()) go(c, "$dest/${c.name}")
            } else {
                val uri = fileForWrite(ctx, pkg, dest)
                f.inputStream().use { inp ->
                    ctx.contentResolver.openOutputStream(uri, "wt")?.use { out -> inp.copyTo(out, 256 * 1024) }
                        ?: throw Exception("No se pudo escribir ${f.name}")
                }
                count++
                progress?.invoke(count)
            }
        }
        val base = clean(toDir).let { if (it.isEmpty()) "" else "$it/" }
        go(local, base + local.name)
        return count
    }

    /** Copia rel (archivo o carpeta) a una carpeta normal. Devuelve la ruta creada. */
    fun copyOut(ctx: Context, pkg: String, rel: String, localDir: File): File {
        val st = stat(ctx, pkg, rel) ?: throw Exception("No existe ${nameOf(rel)}")
        val dest = File(localDir, nameOf(rel).ifEmpty { st.name })
        fun go(r: String, d: File, isDir: Boolean) {
            if (isDir) {
                d.mkdirs()
                for (c in list(ctx, pkg, r) ?: emptyList()) go("$r/${c.name}", File(d, c.name), c.dir)
            } else {
                d.parentFile?.mkdirs()
                ctx.contentResolver.openInputStream(docUri(ctx, pkg, r))?.use { inp ->
                    FileOutputStream(d).use { out -> inp.copyTo(out, 256 * 1024) }
                }
            }
        }
        go(clean(rel), dest, st.dir)
        return dest
    }

    /** Peso total y cantidad de archivos. */
    fun usage(ctx: Context, pkg: String, rel: String): LongArray {
        var size = 0L
        var files = 0L
        fun go(r: String) {
            for (c in list(ctx, pkg, r) ?: return) {
                if (c.dir) go("$r/${c.name}") else {
                    size += c.size
                    files++
                }
            }
        }
        go(clean(rel))
        return longArrayOf(size, files)
    }

    fun b64(data: ByteArray): String = Base64.encodeToString(data, Base64.NO_WRAP)
}
