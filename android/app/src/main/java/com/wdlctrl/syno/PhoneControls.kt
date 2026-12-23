package com.wdlctrl.syno

import android.app.NotificationManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.camera2.CameraAccessException
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.media.AudioManager
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.core.content.ContextCompat

/** Silêncio e lanterna: lê, muda e avisa quando mudam por fora. */
class PhoneControls(private val context: Context, private val onChange: () -> Unit) {
    private val audio = context.getSystemService(AudioManager::class.java)
    private val camera = context.getSystemService(CameraManager::class.java)
    private var watching = false
    private var ringerBefore = AudioManager.RINGER_MODE_NORMAL
    private var torchCamera: String? = null

    /** Nulo enquanto a lanterna não existe ou a câmera está em uso. */
    @Volatile
    var torch: Boolean? = null
        private set

    /** Nulo quando falta o acesso ao "não perturbe", que o Android exige para silenciar. */
    val silent: Boolean?
        get() = if (canSilence(context)) audio.ringerMode == AudioManager.RINGER_MODE_SILENT else null

    private val torchCallback = object : CameraManager.TorchCallback() {
        override fun onTorchModeChanged(cameraId: String, enabled: Boolean) = torchIs(cameraId, enabled)
        override fun onTorchModeUnavailable(cameraId: String) = torchIs(cameraId, null)
    }

    private val ringerReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = onChange()
    }

    private fun torchIs(cameraId: String, state: Boolean?) {
        if (cameraId != torchCamera) return
        torch = state
        onChange()
    }

    fun start() {
        if (watching) return
        watching = true
        torchCamera = findTorch()
        camera.registerTorchCallback(torchCallback, Handler(Looper.getMainLooper()))
        val changes = IntentFilter(AudioManager.RINGER_MODE_CHANGED_ACTION)
        changes.addAction(NotificationManager.ACTION_NOTIFICATION_POLICY_ACCESS_GRANTED_CHANGED)
        ContextCompat.registerReceiver(context, ringerReceiver, changes, ContextCompat.RECEIVER_NOT_EXPORTED)
    }

    fun stop() {
        if (!watching) return
        watching = false
        camera.unregisterTorchCallback(torchCallback)
        context.unregisterReceiver(ringerReceiver)
    }

    fun setSilent(on: Boolean) {
        val now = audio.ringerMode
        if (!canSilence(context) || on == (now == AudioManager.RINGER_MODE_SILENT)) return
        // Quem estava só vibrando volta a vibrar.
        if (on) ringerBefore = now
        audio.ringerMode = if (on) AudioManager.RINGER_MODE_SILENT else ringerBefore
    }

    fun setTorch(on: Boolean) {
        try {
            camera.setTorchMode(torchCamera ?: return, on)
        } catch (e: CameraAccessException) {
            Log.w("syno", "lanterna indisponível", e)
        }
    }

    private fun findTorch(): String? = try {
        camera.cameraIdList.filter { camera.getCameraCharacteristics(it).get(CameraCharacteristics.FLASH_INFO_AVAILABLE) == true }
            .let { withFlash ->
                withFlash.find { camera.getCameraCharacteristics(it).get(CameraCharacteristics.LENS_FACING) == CameraCharacteristics.LENS_FACING_BACK }
                    ?: withFlash.firstOrNull()
            }
    } catch (e: CameraAccessException) {
        null
    }

    companion object {
        fun canSilence(context: Context): Boolean =
            context.getSystemService(NotificationManager::class.java).isNotificationPolicyAccessGranted
    }
}
