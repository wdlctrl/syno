package com.wdlctrl.syno

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.provider.Settings
import android.util.Log
import com.wdlctrl.syno.ffi.Device
import com.wdlctrl.syno.ffi.Event
import com.wdlctrl.syno.ffi.EventListener
import com.wdlctrl.syno.ffi.Feature
import com.wdlctrl.syno.ffi.SynoException
import com.wdlctrl.syno.ffi.SynoNode
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.IOException

data class SynoState(
    val devices: List<Device> = emptyList(),
    val selectedId: String? = null,
    val features: List<Feature> = emptyList(),
    val pairing: Pairing? = null,
) {
    val selected: Device? get() = devices.find { it.id == selectedId }
}

/** Tela de pareamento aberta. `code` é nulo enquanto o código é gerado. */
data class Pairing(val code: String? = null, val busy: Boolean = false)

data class Notice(val text: String, val isError: Boolean = false)

/** Dono do núcleo em Rust; vive enquanto o processo viver. */
class SynoRepository(private val app: Context) : EventListener {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val nodeLock = Mutex()
    private var node: SynoNode? = null
    private var pairingJob: Job? = null

    private val _state = MutableStateFlow(SynoState())
    val state = _state.asStateFlow()

    private val _notices = MutableSharedFlow<Notice>(extraBufferCapacity = 8, onBufferOverflow = BufferOverflow.DROP_OLDEST)
    val notices = _notices.asSharedFlow()

    private suspend fun node(): SynoNode = nodeLock.withLock {
        node ?: withContext(Dispatchers.IO) {
            SynoNode.open(
                dataDir = app.noBackupFilesDir.resolve("syno").path,
                deviceName = Settings.Global.getString(app.contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL,
                osVersion = "Android ${Build.VERSION.RELEASE}",
                listener = this@SynoRepository,
            )
        }.also { node = it }
    }

    fun start() = launch {
        node().start()
        refresh()
    }

    fun stop() = launch {
        node().stop()
        refresh()
    }

    fun networkChanged() = launch { node().networkChanged() }

    private suspend fun refresh() {
        val devices = node().devices()
        val selectedId = _state.value.selectedId?.takeIf { id -> devices.any { it.id == id } } ?: devices.firstOrNull()?.id
        val features = selectedId?.let { node().features(it) }.orEmpty()
        _state.update { it.copy(devices = devices, selectedId = selectedId, features = features) }
    }

    fun select(id: String) = launch {
        _state.update { it.copy(selectedId = id) }
        refresh()
    }

    fun setFeature(key: String, enabled: Boolean) = launch {
        val id = _state.value.selectedId ?: return@launch
        node().setFeature(id, key, enabled)
        refresh()
        if (key == "Battery" && enabled) publishStatus()
    }

    fun remove(id: String) = launch {
        node().removeDevice(id)
        refresh()
    }

    /** Manda o estado do aparelho aos PCs conectados com o recurso ligado. */
    fun publishStatus() = launch {
        val status = try {
            withContext(Dispatchers.IO) { readStatus(app) }
        } catch (e: IOException) {
            Log.w("syno", "não foi possível ler o estado do aparelho", e)
            null
        }
        status?.let { node().publishStatus(it) }
    }

    // ---- Pareamento ----

    /** Mostra um código e o renova enquanto a tela estiver aberta. */
    fun openPairing() {
        pairingJob?.cancel()
        _state.update { it.copy(pairing = Pairing()) }
        pairingJob = launch {
            while (true) {
                val offer = node().startPairing()
                _state.update { s -> s.copy(pairing = s.pairing?.copy(code = offer.code)) }
                delay(offer.expiresInSecs.toLong() * 1000)
            }
        }
    }

    fun closePairing() {
        pairingJob?.cancel()
        _state.update { it.copy(pairing = null) }
        launch { node().cancelPairing() }
    }

    /** `secret` é o código de 6 dígitos ou o conteúdo do QR. */
    fun pair(secret: String) = launch {
        _state.update { it.copy(pairing = it.pairing?.copy(busy = true)) }
        try {
            paired(node().pair(secret))
        } finally {
            _state.update { it.copy(pairing = it.pairing?.copy(busy = false)) }
        }
    }

    private suspend fun paired(name: String) {
        closePairing()
        refresh()
        _notices.emit(Notice("pareado com $name"))
    }

    // ---- Clipboard ----

    fun notify(text: String) {
        _notices.tryEmit(Notice(text, isError = true))
    }

    fun sendText(text: String) = launch { _notices.emit(deliver(text)) }

    /** Envia ao dispositivo selecionado e descreve o resultado. */
    suspend fun deliver(text: String): Notice = try {
        if (_state.value.devices.isEmpty()) refresh()
        val target = _state.value.selected
        if (target == null) {
            Notice("nenhum dispositivo pareado", isError = true)
        } else {
            node().sendText(target.id, text)
            Notice("enviado para ${target.name}")
        }
    } catch (e: SynoException) {
        Notice(e.message.orEmpty(), isError = true)
    }

    override fun onEvent(event: Event) {
        launch {
            when (event) {
                is Event.Paired -> paired(event.name)
                Event.PairingLocked -> {
                    _notices.emit(Notice("códigos errados demais; gerei outro", isError = true))
                    if (_state.value.pairing != null) openPairing()
                }
                Event.ConnectionChanged -> refresh()
                Event.StatusRequested -> publishStatus()
                is Event.TextReceived -> {
                    withContext(Dispatchers.Main) {
                        app.getSystemService(ClipboardManager::class.java)
                            .setPrimaryClip(ClipData.newPlainText("syno", event.text))
                    }
                    _notices.emit(Notice("clipboard recebido"))
                }
            }
        }
    }

    private fun launch(block: suspend CoroutineScope.() -> Unit): Job = scope.launch {
        try {
            block()
        } catch (e: SynoException) {
            Log.w("syno", "operação falhou", e)
            _notices.emit(Notice(e.message.orEmpty(), isError = true))
        }
    }
}
