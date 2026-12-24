package com.wdlctrl.syno

import android.Manifest
import android.content.ContentValues
import android.content.Context
import android.content.pm.PackageManager
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import java.io.File
import java.io.IOException

/** Arquivo aberto e pronto para enviar; continua legível depois que a tela de origem fecha. */
class OutgoingFile(val name: String, val descriptor: ParcelFileDescriptor)

/** Lança [IOException] ou [SecurityException] se o outro app não deixar ler. */
fun openForSending(context: Context, uri: Uri): OutgoingFile {
    val name = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
        ?.use { if (it.moveToFirst()) it.getString(0) else null }
        ?: uri.lastPathSegment ?: "arquivo"
    val opened = context.contentResolver.openFileDescriptor(uri, "r") ?: throw IOException("sem acesso a $name")
    if (opened.statSize >= 0) return OutgoingFile(name, opened)

    // Alguns apps entregam um fluxo sem tamanho; é preciso ter o arquivo inteiro antes.
    val copy = File.createTempFile("envio", null, context.cacheDir)
    try {
        ParcelFileDescriptor.AutoCloseInputStream(opened).use { input -> copy.outputStream().use { input.copyTo(it) } }
        return OutgoingFile(name, ParcelFileDescriptor.open(copy, ParcelFileDescriptor.MODE_READ_ONLY))
    } finally {
        // O descritor aberto mantém o conteúdo até o fim do envio.
        copy.delete()
    }
}

/** O usuário deixou o syno ver os arquivos do telefone. */
fun canBrowseFiles(context: Context): Boolean = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
    Environment.isExternalStorageManager()
} else {
    STORAGE_PERMISSIONS.all { context.checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }
}

/** Antes do Android 11, o acesso é uma permissão comum. */
val STORAGE_PERMISSIONS = arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE)

@Suppress("DEPRECATION")
fun sharedRoot(context: Context): File? = Environment.getExternalStorageDirectory().takeIf { canBrowseFiles(context) }

/** Onde o núcleo grava enquanto recebe. */
fun incomingDir(context: Context): File = context.noBackupFilesDir.resolve("recebidos")

/** Apaga pedaços de envios interrompidos e devolve os recebidos que ainda não saíram daqui. */
fun leftoverFiles(context: Context): List<File> {
    val (parts, complete) = incomingDir(context).listFiles().orEmpty()
        .partition { it.name.startsWith(".syno-") && it.name.endsWith(".part") }
    parts.forEach { it.delete() }
    return complete
}

/** Antes do Android 10, gravar em Downloads exige o mesmo acesso de ver os arquivos. */
fun needsAccessToSave(context: Context): Boolean = Build.VERSION.SDK_INT < Build.VERSION_CODES.Q && !canBrowseFiles(context)

@Suppress("DEPRECATION")
private fun publicDownloads(): File = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).resolve("syno")

/** Onde ficam os recebidos enquanto falta o acesso; os gerenciadores de arquivos quase não a mostram. */
private fun ownDownloads(context: Context): File? = context.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS)

/** Um por vez, para dois arquivos de mesmo nome não disputarem o mesmo lugar. */
@Synchronized
private fun moveInto(dir: File, file: File, name: String): File {
    if (!dir.isDirectory && !dir.mkdirs()) throw IOException("não foi possível criar $dir")
    val base = File(File(name).name)
    val target = generateSequence(1) { it + 1 }
        .map { n -> dir.resolve(if (n == 1) base.name else "${base.nameWithoutExtension} ($n).${base.extension}".trimEnd('.')) }
        .first { !it.exists() }
    try {
        file.copyTo(target)
    } catch (e: IOException) {
        target.delete()
        throw e
    }
    file.delete()
    return target
}

/** Leva para Downloads/syno o que ficou na pasta do app por falta de acesso; devolve quantos foram. */
fun rescueDownloads(context: Context): Int {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q || !canBrowseFiles(context)) return 0
    val waiting = ownDownloads(context)?.listFiles { f -> f.isFile }.orEmpty()
    val moved = waiting.map { moveInto(publicDownloads(), it, it.name).path }
    if (moved.isNotEmpty()) MediaScannerConnection.scanFile(context, moved.toTypedArray(), null, null)
    return moved.size
}

/** Leva o arquivo recebido para Downloads/syno, à vista dos outros apps. Nulo se, sem acesso, ficou na pasta do app. */
fun moveToDownloads(context: Context, received: File, name: String): Uri? {
    if (needsAccessToSave(context)) {
        moveInto(ownDownloads(context) ?: throw IOException("sem armazenamento"), received, name)
        return null
    }
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
        val saved = moveInto(publicDownloads(), received, name)
        MediaScannerConnection.scanFile(context, arrayOf(saved.path), null, null)
        return FileProvider.getUriForFile(context, "${context.packageName}.files", saved)
    }
    val resolver = context.contentResolver
    val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
    val values = ContentValues().apply {
        put(MediaStore.Downloads.DISPLAY_NAME, name)
        put(MediaStore.Downloads.MIME_TYPE, mime ?: "application/octet-stream")
        put(MediaStore.Downloads.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/syno")
        put(MediaStore.Downloads.IS_PENDING, 1)
    }
    val uri = try {
        resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
    } catch (e: IllegalStateException) {
        throw IOException(e)
    } catch (e: IllegalArgumentException) {
        throw IOException(e)
    } ?: throw IOException("Downloads indisponível")
    try {
        val output = resolver.openOutputStream(uri) ?: throw IOException("Downloads indisponível")
        output.use { out -> received.inputStream().use { it.copyTo(out) } }
        resolver.update(uri, ContentValues().apply { put(MediaStore.Downloads.IS_PENDING, 0) }, null, null)
    } catch (e: IOException) {
        resolver.delete(uri, null, null)
        throw e
    }
    received.delete()
    return uri
}
