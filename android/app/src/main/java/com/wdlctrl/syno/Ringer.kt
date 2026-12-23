package com.wdlctrl.syno

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.MediaPlayer
import android.media.RingtoneManager
import android.os.Handler
import android.os.Looper
import android.os.VibrationEffect
import android.os.Vibrator
import android.util.Log
import androidx.core.app.NotificationCompat
import java.io.IOException

private const val CHANNEL = "find"
private const val NOTIFICATION_ID = 2
private const val LONGEST_MS = 60_000L

/** Faz o telefone tocar para ser achado. Toca como alarme, que passa pelo modo silencioso. */
class Ringer(private val context: Context, private val onChange: (Boolean) -> Unit) {
    private val handler = Handler(Looper.getMainLooper())
    private val audio = context.getSystemService(AudioManager::class.java)
    private val notifications = context.getSystemService(NotificationManager::class.java)
    private val vibrator = context.getSystemService(Vibrator::class.java)
    private val attributes = AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_ALARM)
        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
        .build()

    private var player: MediaPlayer? = null
    private var volumeBefore: Int? = null
    private val giveUp = Runnable { silence() }

    fun start() {
        handler.post(::ring)
    }

    private fun ring() {
        handler.removeCallbacks(giveUp)
        handler.postDelayed(giveUp, LONGEST_MS)
        if (volumeBefore == null) {
            volumeBefore = audio.getStreamVolume(AudioManager.STREAM_ALARM)
            setVolume(audio.getStreamMaxVolume(AudioManager.STREAM_ALARM))
            player = play()
            vibrator.vibrate(VibrationEffect.createWaveform(longArrayOf(0, 600, 400), 0), attributes)
            showNotification()
        }
        onChange(true)
    }

    fun stop() {
        handler.post(::silence)
    }

    private fun silence() {
        handler.removeCallbacks(giveUp)
        player?.release()
        player = null
        vibrator.cancel()
        volumeBefore?.let(::setVolume)
        volumeBefore = null
        notifications.cancel(NOTIFICATION_ID)
        onChange(false)
    }

    private fun play(): MediaPlayer? {
        // Nem todo aparelho tem um som de alarme escolhido.
        for (type in listOf(RingtoneManager.TYPE_ALARM, RingtoneManager.TYPE_RINGTONE, RingtoneManager.TYPE_NOTIFICATION)) {
            val sound = RingtoneManager.getActualDefaultRingtoneUri(context, type) ?: continue
            val player = MediaPlayer()
            try {
                player.setAudioAttributes(attributes)
                player.setDataSource(context, sound)
                player.isLooping = true
                player.prepare()
                player.start()
                return player
            } catch (e: IOException) {
                Log.w("syno", "som indisponível", e)
            } catch (e: SecurityException) {
                Log.w("syno", "som sem permissão", e)
            }
            player.release()
        }
        return null
    }

    private fun setVolume(volume: Int) = try {
        audio.setStreamVolume(AudioManager.STREAM_ALARM, volume, 0)
    } catch (e: SecurityException) {
        Log.w("syno", "o não perturbe não deixa mudar o volume", e)
    }

    private fun showNotification() {
        notifications.createNotificationChannel(
            NotificationChannel(CHANNEL, "Achar o telefone", NotificationManager.IMPORTANCE_HIGH).apply { setSound(null, null) }
        )
        val stop = SynoService.stopRinging(context)
        notifications.notify(
            NOTIFICATION_ID,
            NotificationCompat.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_syno)
                .setContentTitle("O PC está procurando este telefone")
                .setContentText("toque para parar o som")
                .setCategory(NotificationCompat.CATEGORY_ALARM)
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
                .setContentIntent(stop)
                .setDeleteIntent(stop)
                .addAction(0, "parar", stop)
                .build(),
        )
    }
}
