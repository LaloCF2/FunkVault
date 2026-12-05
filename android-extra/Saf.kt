package com.lalocf.funkvault

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.util.Base64
import java.io.File
import java.io.FileOutputStream

/**
 * Acceso a Android/data/<paquete> con el selector de carpetas del sistema (SAF),
 * igual que lo hacen los gestores de archivos. Android 11+ no deja leer esas carpetas
 * directo, ni con "acceso a todos los archivos".
 *
 * Las rutas que recibe ("rel") son relativas a la carpeta del paquete, por ejemplo
 * "files/mods/MiMod/_polymod_meta.json".
 */
object Saf {
    const val AUTH = "com.android.externalstorage.documents"
    private const val PREFS = "fv_saf"

    fun baseId(pkg: String) = "primary:Android/data/$pkg"

    fun initialUri(pkg: String): Uri = DocumentsContract.buildDocumentUri(AUTH, baseId(pkg))

    /** Árbol con permiso que cubre la carpeta del paquete (el exacto o uno más arriba). */
    fun tree(ctx: Context, pkg: String): Uri? {
        val want = baseId(pkg)
        val perms = ctx.contentResolver.persistedUriPermissions
        val saved = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(pkg, null)
        val candidates = perms.filter { it.isReadPermission && it.isWritePermission }.map { it.uri }
        saved?.let { s -> candidates.firstOrNull { it.toString() == s }?.let { return it } }
        return candidates.firstOrNull { u ->
            val id = try { DocumentsContract.getTreeDocumentId(u) } catch (e: Exception) { return@firstOrNull false }
            u.authority == AUTH && (id == want || want.startsWith("$id/") || id == "primary:")
        }
    }

    fun remember(ctx: Context, pkg: String, uri: Uri) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(pkg, uri.toString()).apply()
    }

    /** ¿El árbol elegido sirve para este paquete? */
    fun covers(uri: Uri, pkg: String): Boolean {
        val id = try { DocumentsContract.getTreeDocumentId(uri) } catch (e: Exception) { return false }
        val want = baseId(pkg)
        return uri.authority == AUTH && (id == want || want.startsWith("$id/") || id == "primary:")
    }

    fun takePermission(ctx: Context, uri: Uri) {
        ctx.contentResolver.takePersistableUriPermission(
            uri,
            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        )
    }

    private fun clean(rel: String) = rel.trim().trim('/').replace(Regex("/+"), "/")

    fun docId(pkg: String, rel: String): String {
        val r = clean(rel)
        if (r.split('/').any { it == ".." }) throw Exception("Ruta no válida")
        return if (r.isEmpty()) baseId(pkg) else baseId(pkg) + "/" + r
    }

    private fun need(ctx: Context, pkg: String): Uri =
        tree(ctx, pkg) ?: throw Exception("Falta dar acceso a la carpeta de $pkg")

    fun docUri(ctx: Context, pkg: String, rel: String): Uri =
        DocumentsContract.buildDocumentUriUsingTree(need(ctx, pkg), docId(pkg, rel))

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
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(t, docId(pkg, rel))
        return try {
            val out = ArrayList<Item>()
            ctx.contentResolver.query(children, COLS, null, null, null)?.use { c ->
                while (c.moveToNext()) {
                    out.add(
                        Item(
                            c.getString(1) ?: "",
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

    /** Crea la carpeta (y las de arriba que falten). */
    fun mkdirs(ctx: Context, pkg: String, rel: String) {
        val parts = clean(rel).split('/').filter { it.isNotEmpty() }
        var cur = ""
        for (p in parts) {
            val next = if (cur.isEmpty()) p else "$cur/$p"
            val st = stat(ctx, pkg, next)
            if (st == null) {
                DocumentsContract.createDocument(ctx.contentResolver, docUri(ctx, pkg, cur), Document.MIME_TYPE_DIR, p)
                    ?: throw Exception("No se pudo crear la carpeta $p")
            } else if (!st.dir) {
                throw Exception("$next es un archivo, no carpeta")
            }
            cur = next
        }
    }

    /** Uri para escribir un archivo (lo crea si no existe). */
    private fun fileForWrite(ctx: Context, pkg: String, rel: String): Uri {
        val st = stat(ctx, pkg, rel)
        if (st != null) {
            if (st.dir) throw Exception("${nameOf(rel)} es una carpeta")
            return docUri(ctx, pkg, rel)
        }
        val parent = parentOf(rel)
        if (parent.isNotEmpty()) mkdirs(ctx, pkg, parent)
        // octet-stream: así el sistema respeta el nombre exacto (sin cambiar la extensión).
        return DocumentsContract.createDocument(ctx.contentResolver, docUri(ctx, pkg, parent), "application/octet-stream", nameOf(rel))
            ?: throw Exception("No se pudo crear ${nameOf(rel)}")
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
        return try {
            DocumentsContract.deleteDocument(ctx.contentResolver, docUri(ctx, pkg, rel))
        } catch (e: java.io.FileNotFoundException) {
            true
        }
    }

    fun rename(ctx: Context, pkg: String, rel: String, newName: String) {
        if (newName.isBlank() || newName.contains('/')) throw Exception("Nombre no válido")
        val target = (parentOf(rel).let { if (it.isEmpty()) "" else "$it/" }) + newName
        if (!newName.equals(nameOf(rel), ignoreCase = true) && exists(ctx, pkg, target)) {
            throw Exception("Ya existe «$newName»")
        }
        // Solo cambia mayúsculas: Android a veces no lo deja directo, se pasa por un nombre temporal.
        if (newName != nameOf(rel) && newName.equals(nameOf(rel), ignoreCase = true)) {
            val tmp = DocumentsContract.renameDocument(ctx.contentResolver, docUri(ctx, pkg, rel), newName + ".fvtmp")
                ?: throw Exception("No se pudo renombrar")
            DocumentsContract.renameDocument(ctx.contentResolver, tmp, newName) ?: throw Exception("No se pudo renombrar")
            return
        }
        DocumentsContract.renameDocument(ctx.contentResolver, docUri(ctx, pkg, rel), newName)
            ?: throw Exception("No se pudo renombrar")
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
        val dest = File(localDir, st.name.ifEmpty { nameOf(rel) })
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
