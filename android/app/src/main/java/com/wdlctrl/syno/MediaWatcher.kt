package com.wdlctrl.syno

import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.media.MediaMetadata
import android.media.VolumeProvider
import android.media.session.MediaController
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import androidx.core.content.ContextCompat
import androidx.core.graphics.scale
import com.wdlctrl.syno.ffi.PhoneMedia
import com.wdlctrl.syno.ffi.PlayerCommand
import java.io.ByteArrayOutputStream
import kotlin.math.roundToInt

private const val ARTWORK_SIZE = 320
private val STOPPED = setOf(PlaybackState.STATE_NONE, PlaybackState.STATE_STOPPED, PlaybackState.STATE_ERROR)
private val PLAYING = setOf(
    PlaybackState.STATE_PLAYING, PlaybackState.STATE_BUFFERING, PlaybackState.STATE_CONNECTING,
    PlaybackState.STATE_SKIPPING_TO_NEXT, PlaybackState.STATE_SKIPPING_TO_PREVIOUS,
)

/**
 * Acompanha os players do aparelho. O Android só permite com o acesso às notificações, mas não
 * exige que ele tenha ligado o [NotificationListener], o que a Xiaomi às vezes impede.
 */
class MediaWatcher(private val context: Context, private val onChange: () -> Unit) {
    private val handler = Handler(Looper.getMainLooper())
    private val sessions = context.getSystemService(MediaSessionManager::class.java)
    private val listener = ComponentName(context, NotificationListener::class.java)
    private var watching = false
    @Volatile
    private var controllers: List<MediaController> = emptyList()

    private val callback = object : MediaController.Callback() {
        override fun onPlaybackStateChanged(state: PlaybackState?) = onChange()
        override fun onMetadataChanged(metadata: MediaMetadata?) = onChange()
        override fun onAudioInfoChanged(info: MediaController.PlaybackInfo) = onChange()
    }

    private val sessionsChanged = MediaSessionManager.OnActiveSessionsChangedListener { follow(it.orEmpty()) }

    private val volumeChanged = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = onChange()
    }

    /** Acompanha enquanto houver acesso; pode ser chamado de novo a qualquer momento. */
    @Synchronized
    fun update(granted: Boolean) {
        if (granted == watching) return
        try {
            if (granted) start() else stop()
            watching = granted
        } catch (e: SecurityException) {
            Log.w("syno", "o acesso aos players acabou de ser retirado", e)
        }
    }

    private fun start() {
        sessions.addOnActiveSessionsChangedListener(sessionsChanged, listener, handler)
        ContextCompat.registerReceiver(
            context, volumeChanged, IntentFilter("android.media.VOLUME_CHANGED_ACTION"), ContextCompat.RECEIVER_NOT_EXPORTED,
        )
        handler.post { follow(active()) }
    }

    private fun stop() {
        sessions.removeOnActiveSessionsChangedListener(sessionsChanged)
        context.unregisterReceiver(volumeChanged)
        handler.post { follow(emptyList()) }
    }

    /** Sempre na thread principal. */
    private fun follow(now: List<MediaController>) {
        controllers.forEach { it.unregisterCallback(callback) }
        controllers = now.onEach { it.registerCallback(callback, handler) }
        onChange()
    }

    private fun active(): List<MediaController> = try {
        sessions.getActiveSessions(listener)
    } catch (e: SecurityException) {
        emptyList() // O acesso acabou de ser retirado.
    }

    /** O que está tocando; se nada estiver, o último que foi pausado. */
    private fun chosen(choices: NotificationChoices): MediaController? {
        val usable = controllers.filter { c ->
            val state = c.playbackState?.state
            state != null && state !in STOPPED && c.metadata != null && c.packageName != context.packageName && !choices.isMuted(c.packageName)
        }
        return usable.find { it.playbackState?.state in PLAYING } ?: usable.firstOrNull()
    }

    fun read(choices: NotificationChoices): PhoneMedia? {
        val controller = chosen(choices) ?: return null
        val metadata = controller.metadata ?: return null
        val state = controller.playbackState ?: return null
        val title = metadata.first(MediaMetadata.METADATA_KEY_TITLE, MediaMetadata.METADATA_KEY_DISPLAY_TITLE)
        if (title.isEmpty()) return null
        val label = label(controller.packageName)
        choices.remember(controller.packageName, label)

        val playing = state.state in PLAYING
        val duration = metadata.getLong(MediaMetadata.METADATA_KEY_DURATION).takeIf { it > 0 }
        // O player só informa a posição quando algo muda.
        val ahead = if (state.state == PlaybackState.STATE_PLAYING && state.lastPositionUpdateTime > 0) {
            ((SystemClock.elapsedRealtime() - state.lastPositionUpdateTime) * state.playbackSpeed).toLong()
        } else 0
        val position = (state.position + ahead).coerceIn(0, duration ?: Long.MAX_VALUE)
        val artwork = metadata.artwork()?.let(::jpeg)
        return PhoneMedia(
            app = label,
            title = title,
            artist = metadata.first(MediaMetadata.METADATA_KEY_ARTIST, MediaMetadata.METADATA_KEY_ALBUM_ARTIST, MediaMetadata.METADATA_KEY_DISPLAY_SUBTITLE),
            album = metadata.first(MediaMetadata.METADATA_KEY_ALBUM),
            artworkId = artwork?.contentHashCode()?.toLong(),
            artwork = artwork,
            playing = playing,
            position = position.toULong(),
            duration = duration?.toULong(),
            speed = if (state.state == PlaybackState.STATE_PLAYING) state.playbackSpeed.coerceAtLeast(0f) else 0f,
            volume = controller.volumePercent(),
            canNext = state.allows(PlaybackState.ACTION_SKIP_TO_NEXT),
            canPrevious = state.allows(PlaybackState.ACTION_SKIP_TO_PREVIOUS),
            canSeek = duration != null && state.allows(PlaybackState.ACTION_SEEK_TO),
        )
    }

    fun control(choices: NotificationChoices, command: PlayerCommand) {
        val controller = chosen(choices) ?: return
        val controls = controller.transportControls
        when (command) {
            PlayerCommand.Play -> controls.play()
            PlayerCommand.Pause -> controls.pause()
            PlayerCommand.Next -> controls.skipToNext()
            PlayerCommand.Previous -> controls.skipToPrevious()
            is PlayerCommand.Seek -> controls.seekTo(command.position.toLong())
            is PlayerCommand.Volume -> controller.playbackInfo?.let { info ->
                val percent = command.percent.toInt().coerceIn(0, 100)
                controller.setVolumeTo((info.maxVolume * percent / 100f).roundToInt(), 0)
            }
        }
    }

    private fun label(name: String): String = try {
        context.packageManager.getApplicationLabel(context.packageManager.getApplicationInfo(name, 0)).toString()
    } catch (e: PackageManager.NameNotFoundException) {
        name
    }
}

private fun MediaController.volumePercent(): UByte? {
    val info = playbackInfo ?: return null
    if (info.maxVolume <= 0 || info.volumeControl != VolumeProvider.VOLUME_CONTROL_ABSOLUTE) return null
    return (info.currentVolume * 100f / info.maxVolume).roundToInt().coerceIn(0, 100).toUByte()
}

private fun PlaybackState.allows(action: Long) = actions and action != 0L

private fun MediaMetadata.first(vararg keys: String): String =
    keys.firstNotNullOfOrNull { key -> getText(key)?.toString()?.trim()?.takeIf { it.isNotEmpty() } }.orEmpty()

private fun MediaMetadata.artwork(): Bitmap? =
    listOf(MediaMetadata.METADATA_KEY_ALBUM_ART, MediaMetadata.METADATA_KEY_ART, MediaMetadata.METADATA_KEY_DISPLAY_ICON)
        .firstNotNullOfOrNull { getBitmap(it) }

private fun jpeg(source: Bitmap): ByteArray? {
    // Uma capa guardada na memória gráfica não pode ser redesenhada direto.
    val bitmap = if (source.config == Bitmap.Config.HARDWARE) source.copy(Bitmap.Config.ARGB_8888, false) ?: return null else source
    val scale = ARTWORK_SIZE.toFloat() / maxOf(bitmap.width, bitmap.height)
    val small = if (scale >= 1f) bitmap else bitmap.scale(
        (bitmap.width * scale).roundToInt().coerceAtLeast(1), (bitmap.height * scale).roundToInt().coerceAtLeast(1),
    )
    return ByteArrayOutputStream().apply { small.compress(Bitmap.CompressFormat.JPEG, 85, this) }.toByteArray()
}
