package com.wdlctrl.syno

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.media.ThumbnailUtils
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.util.Size
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import com.wdlctrl.syno.ffi.maxImageSize
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.util.UUID

private const val THUMBNAIL_SIZE = 320
private const val THUMBNAIL_QUALITY = 80
private const val PHOTO_QUALITY = 92
/** Maior lado de uma imagem que precisou ser convertida. */
private const val MAX_SIDE = 4096

class OutgoingImage(val data: ByteArray, val mime: String)

/** Lança [IOException] ou [SecurityException] se não for possível ler. */
fun readImage(context: Context, uri: Uri): OutgoingImage {
    val limit = maxImageSize().toInt()
    val original = context.contentResolver.openInputStream(uri)?.use { it.readUpTo(limit) }
    val mime = original?.let(::imageType)
    if (original != null && mime != null) return OutgoingImage(original, mime)

    // HEIC, WebP e fotos enormes: o PC só abre PNG e JPEG.
    val bitmap = decode(context, uri)
    if (bitmap.hasAlpha()) {
        val png = bitmap.encoded(Bitmap.CompressFormat.PNG, 100)
        if (png.size <= limit) return OutgoingImage(png, "image/png")
    }
    val jpeg = bitmap.encoded(Bitmap.CompressFormat.JPEG, PHOTO_QUALITY)
    if (jpeg.size > limit) throw IOException("imagem grande demais")
    return OutgoingImage(jpeg, "image/jpeg")
}

/** Põe a imagem no clipboard; quem colar ganha a leitura só dela. */
fun copyImage(context: Context, data: ByteArray) {
    val extension = when (imageType(data)) {
        "image/png" -> "png"
        "image/jpeg" -> "jpg"
        else -> throw IOException("formato desconhecido")
    }
    val dir = context.cacheDir.resolve("copiadas")
    dir.mkdirs()
    val previous = dir.listFiles().orEmpty()
    // Nome novo a cada vez: alguns apps guardam o que já viram em um endereço.
    val file = dir.resolve("syno-${UUID.randomUUID()}.$extension")
    file.writeBytes(data)
    val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", file)
    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newUri(context.contentResolver, "syno", uri))
    previous.forEach { it.delete() }
}

/** JPEG pequeno de uma foto ou vídeo; nulo se o arquivo não tiver imagem. */
fun thumbnail(file: File): ByteArray? {
    val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase()).orEmpty()
    val video = type.startsWith("video/")
    val bitmap = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        val size = Size(THUMBNAIL_SIZE, THUMBNAIL_SIZE)
        try {
            if (video) ThumbnailUtils.createVideoThumbnail(file, size, null) else ThumbnailUtils.createImageThumbnail(file, size, null)
        } catch (e: IOException) {
            null
        }
    } else if (video) {
        @Suppress("DEPRECATION")
        ThumbnailUtils.createVideoThumbnail(file.path, MediaStore.Video.Thumbnails.MINI_KIND)
    } else {
        sampled(THUMBNAIL_SIZE) { BitmapFactory.decodeFile(file.path, it) }
            ?.let { ThumbnailUtils.extractThumbnail(it, THUMBNAIL_SIZE, THUMBNAIL_SIZE) }
    }
    return bitmap?.encoded(Bitmap.CompressFormat.JPEG, THUMBNAIL_QUALITY)
}

private fun decode(context: Context, uri: Uri): Bitmap {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        return ImageDecoder.decodeBitmap(ImageDecoder.createSource(context.contentResolver, uri)) { decoder, info, _ ->
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            val largest = maxOf(info.size.width, info.size.height)
            if (largest > MAX_SIDE) decoder.setTargetSampleSize((largest + MAX_SIDE - 1) / MAX_SIDE)
        }
    }
    return sampled(MAX_SIDE) { options ->
        context.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, options) }
    } ?: throw IOException("imagem ilegível")
}

private fun sampled(side: Int, decode: (BitmapFactory.Options) -> Bitmap?): Bitmap? {
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    decode(options)
    options.inJustDecodeBounds = false
    options.inSampleSize = 1
    while (maxOf(options.outWidth, options.outHeight) / (options.inSampleSize * 2) >= side) options.inSampleSize *= 2
    return decode(options)
}

private fun imageType(data: ByteArray): String? = when {
    data.startsWith(0x89, 0x50, 0x4E, 0x47) -> "image/png"
    data.startsWith(0xFF, 0xD8, 0xFF) -> "image/jpeg"
    else -> null
}

private fun ByteArray.startsWith(vararg bytes: Int) = size >= bytes.size && bytes.indices.all { this[it] == bytes[it].toByte() }

/** Nulo se passar do limite. */
private fun java.io.InputStream.readUpTo(limit: Int): ByteArray? {
    val out = ByteArrayOutputStream()
    val buffer = ByteArray(64 * 1024)
    while (true) {
        val count = read(buffer)
        if (count < 0) return out.toByteArray()
        if (out.size() + count > limit) return null
        out.write(buffer, 0, count)
    }
}

private fun Bitmap.encoded(format: Bitmap.CompressFormat, quality: Int): ByteArray =
    ByteArrayOutputStream().also { compress(format, quality, it) }.toByteArray()
