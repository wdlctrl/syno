package com.wdlctrl.syno

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import com.wdlctrl.syno.ffi.Device
import com.wdlctrl.syno.ffi.Event
import com.wdlctrl.syno.ffi.EventListener
import com.wdlctrl.syno.ffi.Feature
import com.wdlctrl.syno.ffi.Outcome
import com.wdlctrl.syno.ffi.PhoneMedia
import com.wdlctrl.syno.ffi.ShelfItem
import com.wdlctrl.syno.ffi.SynoException
import com.wdlctrl.syno.ffi.SynoNode
import com.wdlctrl.syno.ffi.Transfer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.channels.Channel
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
import java.io.File
import java.io.IOException

data class SynoState(
    /** Antes disso, a lista vazia não quer dizer que nada foi pareado. */
    val loaded: Boolean = false,
    val devices: List<Device> = emptyList(),
    val selectedId: String? = null,
    val features: List<Feature> = emptyList(),
    val pairing: Pairing? = null,
    /** Só as que estão em andamento ou esperando a conexão voltar. */
    val transfers: List<Transfer> = emptyList(),
    /** O usuário deu ao syno o acesso às notificações nos ajustes do Android. */
    val notificationAccess: Boolean = false,
    /** O acesso foi dado, mas o sistema não ligou a leitura das notificações. */
    val notificationsStuck: Boolean = false,
    val notificationApps: List<NotificationApp> = emptyList(),
    /** Acesso ao "não perturbe", para pôr em silêncio pelo PC. */
    val canSilence: Boolean = false,
    /** Acesso a todos os arquivos, para o PC ver as pastas. */
    val canBrowse: Boolean = false,
    /** Permissão "dispositivos próximos", para o PC ver o que está no Bluetooth. */
    val canSeeBluetooth: Boolean = false,
    val shelf: List<ShelfItem> = emptyList(),
) {
    val selected: Device? get() = devices.find { it.id == selectedId }
}

/** Tela de pareamento aberta. `code` é nulo enquanto o código é gerado. */
data class Pairing(val code: String? = null, val busy: Boolean = false)

/** Arquivo recebido; `uri` é nulo quando o Android não deixa outros apps abrirem. */
data class ReceivedFile(val name: String, val uri: Uri?)

data class Notice(val text: String, val isError: Boolean = false)

/** Dono do núcleo em Rust; vive enquanto o processo viver. */
class SynoRepository(private val app: Context) : EventListener {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    /** Cada uma abre uma foto inteira: poucas por vez, para não faltar memória. */
    private val thumbnails = Dispatchers.IO.limitedParallelism(3)
    private val nodeLock = Mutex()
    private var node: SynoNode? = null
    private var pairingJob: Job? = null

    private val _state = MutableStateFlow(SynoState())
    val state = _state.asStateFlow()

    private val _notices = MutableSharedFlow<Notice>(extraBufferCapacity = 8, onBufferOverflow = BufferOverflow.DROP_OLDEST)
    val notices = _notices.asSharedFlow()

    private val _received = MutableSharedFlow<ReceivedFile>(extraBufferCapacity = 32, onBufferOverflow = BufferOverflow.DROP_OLDEST)
    val received = _received.asSharedFlow()

    private val choices = NotificationChoices(app)
    private val notificationSignal = Channel<Unit>(Channel.CONFLATED)
    private val notificationLock = Mutex()
    /** O que os PCs já sabem; nulo enquanto não houver o que comparar. */
    private var mirrored: Map<String, Mirrored>? = null

    private val peripheralSignal = Channel<Unit>(Channel.CONFLATED)

    private val mediaSignal = Channel<Unit>(Channel.CONFLATED)
    private val mediaLock = Mutex()
    private val media = MediaWatcher(app) { mediaChanged() }
    @Volatile
    private var running = false
    private var sentMedia: PhoneMedia? = null
    private var sentMediaAccess: Boolean? = null

    private val ringer = Ringer(app) { ringing -> launch { node().publishRinging(ringing) } }
    private val controls = PhoneControls(app) { publishControls() }

    init {
        launch {
            for (signal in notificationSignal) {
                // Os apps costumam mexer em várias de uma vez.
                delay(150)
                syncNotifications()
            }
        }
        launch {
            for (signal in peripheralSignal) {
                // O aviso chega antes de o sistema terminar de conectar ou desconectar.
                delay(1500)
                publishStatus().join()
            }
        }
        launch {
            for (signal in mediaSignal) {
                // Trocar de faixa muda título, capa e posição em sequência.
                delay(100)
                publishMedia()
            }
        }
    }

    private suspend fun node(): SynoNode = nodeLock.withLock {
        node ?: withContext(Dispatchers.IO) {
            // Antes de abrir: depois disso, os pedaços podem ser de um recebimento em andamento.
            val leftovers = leftoverFiles(app)
            launch { leftovers.forEach { keep(it, it.name) } }
            SynoNode.open(
                dataDir = app.noBackupFilesDir.resolve("syno").path,
                incomingDir = incomingDir(app).path,
                deviceName = Settings.Global.getString(app.contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL,
                osVersion = "Android ${Build.VERSION.RELEASE}",
                listener = this@SynoRepository,
            ).apply { setSharedRoot(sharedRoot(app)?.path) }
        }.also { node = it }
    }

    fun start() = launch {
        controls.start()
        running = true
        refreshAccess()
        node().start()
        refresh()
    }

    fun stop() = launch {
        controls.stop()
        running = false
        media.update(false)
        ringer.stop()
        node().stop()
        refresh()
    }

    fun networkChanged() = launch { node().networkChanged() }

    private suspend fun refresh() {
        val devices = node().devices()
        val selectedId = _state.value.selectedId?.takeIf { id -> devices.any { it.id == id } } ?: devices.firstOrNull()?.id
        val features = selectedId?.let { node().features(it) }.orEmpty()
        val shelf = node().shelf()
        _state.update { it.copy(loaded = true, devices = devices, selectedId = selectedId, features = features, shelf = shelf) }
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
        if (key == "Notifications" && enabled) publishNotifications()
        if (key == "MediaControls" && enabled) publishMedia(everything = true)
        if (key == "PhoneControls" && enabled) publishControls()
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

    fun peripheralsChanged() {
        peripheralSignal.trySend(Unit)
    }

    // ---- Notificações ----

    fun notificationsChanged() {
        notificationSignal.trySend(Unit)
    }

    /** Relê o acesso, que muda fora do app, e a lista de apps. */
    fun refreshAccess() = launch {
        val granted = NotificationListener.isGranted(app)
        media.update(granted && running)
        _state.update {
            it.copy(
                notificationAccess = granted,
                notificationsStuck = granted && NotificationListener.current == null,
                notificationApps = choices.all(),
                canSilence = PhoneControls.canSilence(app),
                canBrowse = canBrowseFiles(app),
                canSeeBluetooth = canSeeBluetooth(app),
            )
        }
        try {
            val moved = withContext(Dispatchers.IO) { rescueDownloads(app) }
            if (moved > 0) _notices.emit(Notice(if (moved == 1) "1 arquivo levado para Downloads/syno" else "$moved arquivos levados para Downloads/syno"))
        } catch (e: IOException) {
            // Continuam na pasta do app, para tentar na próxima vez.
            Log.w("syno", "recebidos não foram para Downloads", e)
        }
        node().setSharedRoot(sharedRoot(app)?.path)
    }

    fun muteApp(id: String, muted: Boolean) {
        choices.setMuted(id, muted)
        refreshAccess()
        notificationsChanged()
        mediaChanged()
    }

    private fun publishNotifications() = launch { syncNotifications(everything = true) }

    /** Manda só a diferença, ou tudo quando um PC pede ou o acesso muda. */
    private suspend fun syncNotifications(everything: Boolean = false) = notificationLock.withLock {
        val listener = NotificationListener.current
        val now = listener?.read(choices)?.associateBy { it.item.id }
        val before = mirrored
        mirrored = now
        refreshAccess()
        try {
            if (everything || now == null || before == null) {
                node().publishNotifications(NotificationListener.isGranted(app), now?.values?.map { it.item }.orEmpty())
                return@withLock
            }
            (before.keys - now.keys).forEach { node().removeNotification(it) }
            // Da mais antiga para a mais nova, para os avisos saírem na ordem.
            now.values.reversed().forEach { new ->
                val old = before[new.item.id]
                if (old != null && old.item.sameAs(new.item)) return@forEach
                val fresh = old == null || (!new.alertsOnce && old.item.text != new.item.text)
                node().postNotification(new.item.copy(alert = new.audible && fresh))
            }
        } catch (e: SynoException) {
            // Quem reconectar pede a lista inteira.
            Log.w("syno", "notificações não enviadas", e)
        }
    }

    // ---- Achar e controlar o telefone ----

    fun stopRinging() {
        ringer.stop()
    }

    private fun publishControls() {
        launch { node().publishControls(controls.silent, controls.torch) }
    }

    // ---- Mídia ----

    fun mediaChanged() {
        mediaSignal.trySend(Unit)
    }

    /** A capa só vai junto quando muda ou quando um PC pede tudo. */
    private suspend fun publishMedia(everything: Boolean = false) = mediaLock.withLock {
        val now = media.read(choices)
        val before = sentMedia
        val granted = NotificationListener.isGranted(app)
        if (!everything && now == null && before == null && granted == sentMediaAccess) return@withLock
        sentMediaAccess = granted
        sentMedia = now?.copy(artwork = null)
        val sameArtwork = !everything && now?.artworkId == before?.artworkId
        node().publishMedia(granted, if (sameArtwork) now?.copy(artwork = null) else now)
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
    suspend fun deliver(text: String): Notice = deliver { node().sendText(it.id, text) }

    /** Nulo se não for possível ler a imagem. */
    suspend fun openImage(uri: Uri): OutgoingImage? = withContext(Dispatchers.IO) {
        try {
            readImage(app, uri)
        } catch (e: IOException) {
            Log.w("syno", "imagem ilegível", e)
            null
        } catch (e: SecurityException) {
            Log.w("syno", "imagem sem permissão", e)
            null
        }
    }

    fun sendImage(uri: Uri) {
        launch { _notices.emit(deliverImage(openImage(uri))) }
    }

    suspend fun deliverImage(image: OutgoingImage?): Notice =
        if (image == null) Notice("não foi possível ler a imagem", isError = true)
        else deliver { node().sendImage(it.id, image.data, image.mime) }

    private suspend fun deliver(send: suspend (Device) -> Unit): Notice = try {
        if (_state.value.devices.isEmpty()) refresh()
        val target = _state.value.selected
        if (target == null) {
            Notice("nenhum dispositivo pareado", isError = true)
        } else {
            send(target)
            Notice("enviado para ${target.name}")
        }
    } catch (e: SynoException) {
        Notice(e.message.orEmpty(), isError = true)
    }

    // ---- Prateleira ----

    fun shelveText(text: String) = launch { _notices.emit(shelve(text)) }

    fun shelveFiles(uris: List<Uri>) = launch { _notices.emit(shelve(open(uris), uris.size)) }

    suspend fun shelve(text: String): Notice = shelving { node().shelveText(text) }

    /** `chosen` é quantos o usuário escolheu, contando os que não abriram. */
    suspend fun shelve(files: List<OutgoingFile>, chosen: Int): Notice {
        val pending = ArrayDeque(files)
        return try {
            shelving {
                while (pending.isNotEmpty()) {
                    val file = pending.removeFirst()
                    node().shelveFile(file.name, file.descriptor.detachFd())
                }
            }.takeIf { it.isError || files.size == chosen } ?: Notice("não foi possível ler ${chosen - files.size}", isError = true)
        } finally {
            pending.forEach { it.descriptor.close() }
        }
    }

    private suspend fun shelving(put: suspend () -> Unit): Notice = try {
        put()
        val on = _state.value.features.any { it.key == "Shelf" && it.enabled }
        Notice(if (on) "guardado na prateleira" else "guardado só aqui: ligue a prateleira em recursos")
    } catch (e: SynoException) {
        Notice(e.message.orEmpty(), isError = true)
    }

    fun copyFromShelf(item: ShelfItem) = launch {
        val text = item.text
        val path = item.path
        if (text != null) {
            withContext(Dispatchers.Main) {
                app.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("syno", text))
            }
        } else if (path != null) {
            val image = openImage(Uri.fromFile(File(path)))
                ?: return@launch _notices.emit(Notice("não foi possível ler a imagem", isError = true))
            try {
                withContext(Dispatchers.IO) { copyImage(app, image.data) }
            } catch (e: IOException) {
                Log.w("syno", "imagem não copiada", e)
                return@launch _notices.emit(Notice("não foi possível copiar a imagem", isError = true))
            }
        }
        _notices.emit(Notice("copiado, pronto para colar"))
    }

    fun saveFromShelf(item: ShelfItem) = launch {
        val file = File(node().saveFromShelf(item.id))
        try {
            val uri = withContext(Dispatchers.IO) { moveToDownloads(app, file, item.name ?: file.name) }
            _notices.emit(Notice(if (uri == null) "salvo na pasta do syno; dê o acesso para ir a Downloads" else "salvo em Downloads/syno"))
        } catch (e: IOException) {
            Log.w("syno", "arquivo da prateleira não foi para Downloads", e)
            file.delete()
            _notices.emit(Notice("sem espaço ou acesso para guardar em Downloads", isError = true))
        }
    }

    fun unshelve(id: String) = launch { node().unshelve(id) }

    // ---- Arquivos ----

    /** Abre os arquivos escolhidos; os que não puderem ser lidos ficam de fora. */
    suspend fun open(uris: List<Uri>): List<OutgoingFile> = withContext(Dispatchers.IO) {
        uris.mapNotNull { uri ->
            try {
                openForSending(app, uri)
            } catch (e: IOException) {
                Log.w("syno", "arquivo ilegível", e)
                null
            } catch (e: SecurityException) {
                Log.w("syno", "arquivo sem permissão", e)
                null
            }
        }
    }

    fun sendFiles(uris: List<Uri>) = launch {
        val files = open(uris)
        _notices.emit(deliverFiles(files, unreadable = uris.size - files.size))
    }

    /** Envia um por vez ao dispositivo selecionado e descreve o resultado. */
    suspend fun deliverFiles(files: List<OutgoingFile>, unreadable: Int): Notice {
        if (files.isEmpty()) return Notice("não foi possível ler o arquivo", isError = true)
        val pending = ArrayDeque(files)
        return try {
            if (_state.value.devices.isEmpty()) refresh()
            val target = _state.value.selected ?: return Notice("nenhum dispositivo pareado", isError = true)
            while (pending.isNotEmpty()) {
                val file = pending.removeFirst()
                node().sendFile(target.id, file.name, file.descriptor.detachFd())
            }
            val sent = if (files.size == 1) "${files[0].name} enviado" else "${files.size} arquivos enviados"
            if (unreadable > 0) Notice("$sent; não foi possível ler $unreadable", isError = true)
            else Notice("$sent para ${target.name}")
        } catch (e: SynoException) {
            Notice(e.message.orEmpty(), isError = true)
        } finally {
            pending.forEach { it.descriptor.close() }
        }
    }

    fun cancelTransfer(id: String) = launch { node().cancelTransfer(id) }

    private fun transferChanged(transfer: Transfer) {
        val active = transfer.outcome is Outcome.Active || transfer.outcome is Outcome.Waiting
        _state.update { s ->
            val known = s.transfers.any { it.id == transfer.id }
            s.copy(
                transfers = when {
                    !active -> s.transfers.filter { it.id != transfer.id }
                    known -> s.transfers.map { if (it.id == transfer.id) transfer else it }
                    else -> s.transfers + transfer
                }
            )
        }
        // Quem envia já recebe o resultado em `deliverFiles`.
        if (active || !transfer.incoming) return
        launch {
            when (val outcome = transfer.outcome) {
                is Outcome.Done -> {
                    val file = File(outcome.path ?: return@launch)
                    if (file.parentFile == incomingDir(app)) keep(file, transfer.name) else placed(file)
                }
                is Outcome.Failed -> _notices.emit(Notice("${transfer.name}: ${outcome.reason}", isError = true))
                else -> {}
            }
        }
    }

    /** O PC já gravou na pasta escolhida; falta só a galeria e os outros apps saberem. */
    private suspend fun placed(file: File) {
        MediaScannerConnection.scanFile(app, arrayOf(file.path), null, null)
        _notices.emit(Notice("${file.name} recebido, em ${file.parentFile?.name}"))
    }

    private suspend fun keep(received: File, name: String) {
        try {
            val uri = withContext(Dispatchers.IO) { moveToDownloads(app, received, name) }
            _received.emit(ReceivedFile(name, uri))
            _notices.emit(Notice("$name recebido"))
        } catch (e: IOException) {
            Log.w("syno", "arquivo recebido não foi para Downloads", e)
            // Continua guardado no app, para tentar na próxima vez que ele abrir.
            _notices.emit(Notice("sem espaço ou acesso para guardar $name em Downloads", isError = true))
        }
    }

    override fun onEvent(event: Event) {
        // Em ordem e sem corrotina, para o fim nunca ser aplicado antes do progresso.
        if (event is Event.TransferChanged) return transferChanged(event.transfer)
        launch {
            when (event) {
                is Event.Paired -> paired(event.name)
                Event.PairingLocked -> {
                    _notices.emit(Notice("códigos errados demais; gerei outro", isError = true))
                    if (_state.value.pairing != null) openPairing()
                }
                Event.ConnectionChanged -> refresh()
                Event.StatusRequested -> publishStatus()
                Event.NotificationsRequested -> publishNotifications()
                Event.RingRequested -> ringer.start()
                Event.RingStopped -> ringer.stop()
                Event.ControlsRequested -> publishControls()
                Event.AppsRequested -> node().publishApps(withContext(Dispatchers.IO) { installedApps(app) })
                is Event.SilentChanged -> {
                    controls.setSilent(event.on)
                    publishControls()
                }
                is Event.TorchChanged -> controls.setTorch(event.on)
                Event.MediaRequested -> publishMedia(everything = true)
                is Event.MediaCommanded -> {
                    media.control(choices, event.command)
                    mediaChanged()
                }
                is Event.NotificationDismissed -> NotificationListener.current?.dismiss(event.id)
                is Event.NotificationActed -> {
                    val done = NotificationListener.current?.act(event.id, event.actionId, event.reply) ?: false
                    // A notificação mudou no caminho: o PC precisa ver como ela está.
                    if (!done) publishNotifications()
                }
                is Event.TransferChanged -> {}
                Event.ShelfChanged -> {
                    val shelf = node().shelf()
                    _state.update { it.copy(shelf = shelf) }
                }
                is Event.ThumbnailRequested -> {
                    val data = withContext(thumbnails) { node().sharedFile(event.path)?.let { thumbnail(File(it)) } }
                    node().sendThumbnail(event.deviceId, event.id, data)
                }
                is Event.ImageReceived -> try {
                    withContext(Dispatchers.IO) { copyImage(app, event.data) }
                    _notices.emit(Notice("imagem recebida, pronta para colar"))
                } catch (e: IOException) {
                    Log.w("syno", "imagem não copiada", e)
                    _notices.emit(Notice("não foi possível copiar a imagem que chegou", isError = true))
                }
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
