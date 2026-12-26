package com.wdlctrl.syno.ui

import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.wdlctrl.syno.Notice
import com.wdlctrl.syno.Pairing
import com.wdlctrl.syno.R
import com.wdlctrl.syno.SynoState
import com.wdlctrl.syno.ffi.Device
import com.wdlctrl.syno.ffi.Feature
import com.wdlctrl.syno.ffi.Outcome
import com.wdlctrl.syno.ffi.Transfer
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

/** Recursos que dependem do acesso às notificações. */
val NEEDS_NOTIFICATION_ACCESS = setOf("Notifications", "MediaControls")

private val TABS = listOf("dispositivos", "recursos", "prateleira", "ajustes")

@Composable
fun MainScreen(
    state: SynoState,
    notices: Flow<Notice>,
    onSelect: (String) -> Unit,
    onRemove: (String) -> Unit,
    onToggle: (String, Boolean) -> Unit,
    onOpenNotificationAccess: () -> Unit,
    onOpenSilenceAccess: () -> Unit,
    onOpenFileAccess: () -> Unit,
    onAskBluetooth: () -> Unit,
    onOpenAppInfo: () -> Unit,
    onMuteApp: (String, Boolean) -> Unit,
    onSendClipboard: () -> Unit,
    shelf: ShelfActions,
    onSendFiles: () -> Unit,
    onCancelTransfer: (String) -> Unit,
    onOpenPairing: () -> Unit,
    onClosePairing: () -> Unit,
    onPair: (String) -> Unit,
    onScanQr: () -> Unit,
    look: Look,
    onLook: (Look) -> Unit,
) {
    val pager = rememberPagerState { TABS.size }
    val scope = rememberCoroutineScope()
    val openTab: (Int) -> Unit = { scope.launch { pager.animateScrollToPage(it) } }
    // Voltar leva à primeira aba antes de sair do app.
    BackHandler(pager.targetPage != 0) { openTab(0) }
    var query by rememberSaveable { mutableStateOf("") }
    var notice by remember { mutableStateOf<Notice?>(null) }
    LaunchedEffect(notices) {
        notices.collectLatest {
            notice = it
            delay(3000)
            notice = null
        }
    }

    // Com o telefone deitado, a câmera e os botões do sistema ficam nas laterais.
    val sides = WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal)
    Box(Modifier.fillMaxSize().background(SynoColors.bg).windowInsetsPadding(sides)) {
        Column(Modifier.fillMaxSize().statusBarsPadding()) {
            Row(
                Modifier.padding(horizontal = 24.dp, vertical = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Dot(state.devices.any { it.connected })
                Text(plural(state.devices.size, "dispositivo pareado", "dispositivos pareados"), style = mono())
            }
            SynoInput(
                query, { query = it }, "filtrar dispositivos, recursos...",
                Modifier.fillMaxWidth().padding(horizontal = 20.dp),
            )
            Panorama(pager.targetPage, openTab)
            HorizontalDivider(Modifier.padding(horizontal = 20.dp), color = SynoColors.line)

            HorizontalPager(pager, Modifier.weight(1f)) { page ->
                when (page) {
                    0 -> Devices(state, query, onSelect, onRemove, onOpenPairing)
                    1 -> Features(state, query) { key, enabled ->
                        onToggle(key, enabled)
                        // Quem volta da tela do Android encontra a explicação em ajustes.
                        val missing = key in NEEDS_NOTIFICATION_ACCESS && !state.notificationAccess || key == "FileManager" && !state.canBrowse
                        if (enabled && missing) openTab(TABS.lastIndex)
                    }
                    2 -> Shelf(state, query, shelf) { onToggle("Shelf", true) }
                    else -> Settings(state, query, onOpenNotificationAccess, onOpenSilenceAccess, onOpenFileAccess, onAskBluetooth, onOpenAppInfo, onMuteApp, look, onLook)
                }
            }
            state.transfers.forEach { TransferRow(it) { onCancelTransfer(it.id) } }
            BottomBar(state.selected, onOpenPairing, onSendFiles, onSendClipboard)
        }

        PairingSheet(state.pairing, onClosePairing, onPair, onScanQr)

        AnimatedVisibility(
            notice != null, Modifier.align(Alignment.TopCenter).statusBarsPadding().padding(top = 60.dp, start = 20.dp, end = 20.dp),
            enter = fadeIn(), exit = fadeOut(),
        ) {
            // Mantém o texto durante a animação de saída.
            val shown = remember { mutableStateOf(notice) }
            notice?.let { shown.value = it }
            shown.value?.let { Toast(it) }
        }
    }
}

/**
 * Títulos grandes que deslizam até a aba escolhida. Um pedaço da aba anterior
 * fica sempre à vista, para dar para voltar tocando nele.
 */
@Composable
private fun Panorama(selected: Int, onSelect: (Int) -> Unit) {
    val widths = remember { mutableStateListOf(*Array(TABS.size) { 0 }) }
    val scroll = rememberScrollState()
    val peek = with(LocalDensity.current) { 56.dp.roundToPx() }
    val target = (widths.take(selected).sum() - peek).coerceAtLeast(0)
    LaunchedEffect(target, scroll.maxValue) { scroll.animateScrollTo(target) }
    Box(Modifier.fillMaxWidth().padding(vertical = 12.dp)) {
        Row(Modifier.horizontalScroll(scroll).padding(start = 20.dp)) {
            TABS.forEachIndexed { index, title ->
                val current = index == selected
                Text(
                    title,
                    style = sans(if (current) 53 else 30, if (current) SynoColors.fg else SynoColors.faint, FontWeight.ExtraLight)
                        .copy(letterSpacing = if (current) (-2.1).sp else (-0.9).sp),
                    maxLines = 1,
                    modifier = Modifier
                        .alignByBaseline()
                        .onSizeChanged { widths[index] = it.width }
                        .clickable(remember { MutableInteractionSource() }, indication = null) { onSelect(index) }
                        .padding(end = 18.dp),
                )
            }
        }
    }
}

@Composable
private fun Devices(state: SynoState, query: String, onSelect: (String) -> Unit, onRemove: (String) -> Unit, onPair: () -> Unit) {
    if (state.devices.isEmpty()) {
        Column(
            Modifier.fillMaxSize(),
            verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text("nenhum dispositivo pareado", style = mono(13))
            SynoButton("parear novo dispositivo", onPair)
        }
        return
    }
    LazyColumn(Modifier.fillMaxSize()) {
        items(state.devices.filter { it.name.contains(query, ignoreCase = true) }, key = { it.id }) { device ->
            DeviceRow(device, device.id == state.selectedId, { onSelect(device.id) }, { onRemove(device.id) })
            HorizontalDivider(color = SynoColors.raised)
        }
    }
}

@Composable
private fun DeviceRow(device: Device, selected: Boolean, onClick: () -> Unit, onRemove: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).padding(start = 20.dp, end = 8.dp, top = 10.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    device.name,
                    style = sans(16, if (selected) SynoColors.accentText else SynoColors.text, if (selected) FontWeight.Medium else FontWeight.Normal),
                    maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false),
                )
                Text(device.platform, style = mono())
            }
            Row {
                Text(
                    if (device.connected) "conectado" else "fora de alcance",
                    style = mono(color = if (device.connected) SynoColors.accentText else SynoColors.label),
                )
                Text(" • ${device.osVersion} • ${device.appVersion}", style = mono(), maxLines = 1)
            }
        }
        SynoIconButton(R.drawable.ic_trash, "Desfazer pareamento com ${device.name}", onRemove)
    }
}

@Composable
private fun Features(state: SynoState, query: String, onToggle: (String, Boolean) -> Unit) {
    if (state.selected == null) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text("nenhum dispositivo selecionado", style = mono(13))
        }
        return
    }
    LazyColumn(Modifier.fillMaxSize()) {
        items(state.features.filter { featureLabel(it.key).contains(query, ignoreCase = true) }, key = { it.key }) {
            FeatureRow(it) { enabled -> onToggle(it.key, enabled) }
        }
    }
}

@Composable
private fun FeatureRow(feature: Feature, onToggle: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().alpha(if (feature.available) 1f else 0.4f).padding(horizontal = 20.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(featureLabel(feature.key), style = sans(15, weight = if (feature.enabled) FontWeight.Medium else FontWeight.Normal))
            Text(if (feature.available) "disponível" else "ainda não disponível", style = mono())
        }
        SynoSwitch(feature.enabled, onToggle, feature.available)
    }
}

private val isXiaomi = Build.MANUFACTURER.equals("xiaomi", ignoreCase = true)

@Composable
private fun NotificationSettings(state: SynoState, query: String, onOpenAccess: () -> Unit, onOpenAppInfo: () -> Unit, onMute: (String, Boolean) -> Unit) {
    SynoSection("notificações e mídia no PC") {
        if (!state.notificationAccess) {
            Text("o Android pede que você dê ao syno o acesso às notificações, que também libera os controles de mídia", style = mono())
            SynoButton("dar acesso", onOpenAccess)
            // Desde o Android 13, apps instalados por um arquivo APK começam com esse acesso travado.
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                Text("o Android bloqueou?", style = sans(15), modifier = Modifier.padding(top = 8.dp))
                listOf(
                    "1. toque em \"dar acesso\", tente ligar o syno e feche o aviso de bloqueio",
                    "2. volte aqui e abra as informações do app",
                    "3. nos três pontinhos do canto, toque em \"permitir configurações restritas\"",
                    "4. volte aqui e toque em \"dar acesso\" de novo",
                ).forEach { Text(it, style = mono()) }
                SynoButton("abrir informações do app", onOpenAppInfo)
            }
            return@SynoSection
        }
        if (state.notificationsStuck) {
            Text("o Android não religou a leitura das notificações. tire o acesso do syno e dê de novo", style = mono())
            if (isXiaomi) Text("para isso não se repetir, ligue \"início automático\" nas informações do app", style = mono())
            SynoButton("abrir o acesso", onOpenAccess)
        }
        Text("o que estiver desligado aqui não sai do telefone", style = mono())
        val apps = state.notificationApps.filter { it.label.contains(query, ignoreCase = true) }
        if (apps.isEmpty()) Text("os apps aparecem aqui quando mandarem uma notificação ou tocarem algo", style = mono())
        apps.forEach { app ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(app.label, style = sans(15), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                SynoSwitch(!app.muted, { onMute(app.id, !it) })
            }
        }
        Command("tirar o acesso do syno", onOpenAccess, Modifier.offset(x = (-4).dp))
    }
}

@Composable
private fun Settings(
    state: SynoState,
    query: String,
    onOpenAccess: () -> Unit,
    onOpenSilenceAccess: () -> Unit,
    onOpenFileAccess: () -> Unit,
    onAskBluetooth: () -> Unit,
    onOpenAppInfo: () -> Unit,
    onMute: (String, Boolean) -> Unit,
    look: Look,
    onLook: (Look) -> Unit,
) {
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(36.dp),
    ) {
        NotificationSettings(state, query, onOpenAccess, onOpenAppInfo, onMute)
        if (!state.canBrowse) SynoSection("arquivos pelo PC") {
            Text("para o PC ver as pastas, baixar e enviar arquivos, o Android pede o acesso a todos os arquivos", style = mono())
            SynoButton("dar acesso", onOpenFileAccess)
        }
        if (!state.canSeeBluetooth) SynoSection("conectados ao telefone") {
            Text("para o PC mostrar o fone, o relógio e o que mais estiver no Bluetooth, o Android pede a permissão \"dispositivos próximos\"", style = mono())
            SynoButton("dar acesso", onAskBluetooth)
        }
        if (!state.canSilence) SynoSection("silêncio pelo PC") {
            Text("para o PC pôr o telefone em silêncio, o Android pede o acesso ao \"não perturbe\"", style = mono())
            SynoButton("dar acesso", onOpenSilenceAccess)
        }
        // A Xiaomi impede os apps de iniciar sozinhos e não informa se o usuário já liberou.
        if (isXiaomi) SynoSection("voltar sozinho") {
            Text("para o syno e as notificações voltarem depois de reiniciar o telefone ou atualizar o app, ligue \"início automático\" nas informações do app", style = mono())
            SynoButton("abrir informações do app", onOpenAppInfo)
        }
        SynoSection("tema") {
            SynoOptions(Look.entries.map { it to it.label }, look, onLook)
        }
        SynoSection("privacidade") {
            listOf(
                "conexões apenas na rede local",
                "criptografia de ponta a ponta (TLS 1.3)",
                "nenhuma conta ou nuvem necessária",
                "chave guardada nos dados privados do app, fora do backup",
            ).forEach { Text(it, style = mono()) }
        }
        SynoSection("clipboard") {
            Text("o que o PC envia chega mesmo com o app fechado", style = mono())
            Text("para enviar ao PC, use o botão abaixo ou Compartilhar em outro app: o Android não deixa ler o clipboard em segundo plano", style = mono())
        }
    }
}

@Composable
private fun TransferRow(transfer: Transfer, onCancel: () -> Unit) {
    val done = if (transfer.size == 0uL) 1f else (transfer.transferred.toDouble() / transfer.size.toDouble()).toFloat()
    Column(Modifier.fillMaxWidth().background(SynoColors.surface)) {
        Box(Modifier.fillMaxWidth().height(2.dp).background(SynoColors.line)) {
            Box(Modifier.fillMaxWidth(done.coerceIn(0f, 1f)).height(2.dp).background(SynoColors.fg))
        }
        Row(Modifier.padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(
                "${if (transfer.incoming) "recebendo" else "enviando"} ${transfer.name}",
                style = mono(), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
            )
            Text("${if (transfer.outcome is Outcome.Waiting) "aguardando conexão · " else ""}${(done * 100).toInt()}%", style = mono(color = SynoColors.text))
            Command("cancelar", onCancel, Modifier.padding(horizontal = 8.dp))
        }
    }
}

@Composable
private fun BottomBar(selected: Device?, onPair: () -> Unit, onSendFiles: () -> Unit, onSend: () -> Unit) {
    val connected = selected?.connected == true
    Row(
        Modifier.fillMaxWidth().background(SynoColors.surface).navigationBarsPadding().padding(start = 20.dp, end = 8.dp, top = 4.dp, bottom = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Dot(connected)
        Text(
            if (connected) "conectado a ${selected.name}" else "desconectado",
            style = mono(), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
        )
        SynoIconButton(R.drawable.ic_add, "Parear novo dispositivo", onPair)
        SynoIconButton(R.drawable.ic_file, "Enviar arquivos", onSendFiles)
        SynoIconButton(R.drawable.ic_clipboard, "Enviar clipboard", onSend)
    }
}

@Composable
private fun PairingSheet(pairing: Pairing?, onClose: () -> Unit, onPair: (String) -> Unit, onScanQr: () -> Unit) {
    BackHandler(pairing != null, onClose)
    // O que se digita não pode ir para a busca, que fica atrás do painel.
    val focus = LocalFocusManager.current
    LaunchedEffect(pairing != null) { focus.clearFocus() }
    AnimatedVisibility(pairing != null, enter = fadeIn(), exit = fadeOut()) {
        Box(
            Modifier.fillMaxSize().background(SynoColors.scrim)
                .clickable(remember { MutableInteractionSource() }, indication = null, onClick = onClose)
        )
    }
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
        AnimatedVisibility(pairing != null, enter = slideInVertically { it }, exit = slideOutVertically { it }) {
            var code by remember { mutableStateOf("") }
            val busy = pairing?.busy == true
            val submit = { if (!busy && code.isNotBlank()) onPair(code.trim()) }
            val shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp)
            Column(
                Modifier
                    .fillMaxWidth()
                    .background(SynoColors.surface, shape)
                    .border(1.dp, SynoColors.line, shape)
                    // Tocar no painel não fecha.
                    .clickable(remember { MutableInteractionSource() }, indication = null) {}
                    .imePadding()
                    .navigationBarsPadding()
                    .padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text("parear dispositivo", style = sans(16, weight = FontWeight.Medium))
                Text("os dois precisam estar na mesma rede", style = mono())
                SynoButton("escanear QR code do computador", onScanQr, Modifier.fillMaxWidth(), enabled = !busy)

                Text("ou digite o código que o computador mostra", style = mono())
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    SynoInput(
                        code, { code = it }, "000000", Modifier.weight(1f),
                        style = mono(20, SynoColors.fg).copy(letterSpacing = 4.sp, textAlign = TextAlign.Center),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
                        keyboardActions = KeyboardActions(onDone = { submit() }),
                    )
                    SynoButton(if (busy) "procurando…" else "parear", submit, enabled = !busy && code.isNotBlank())
                }

                Text("ou digite este código no computador", style = mono())
                Text(pairing?.code ?: "······", style = mono(30, SynoColors.fg).copy(letterSpacing = 8.sp))
            }
        }
    }
}

@Composable
private fun Toast(notice: Notice) {
    Row(
        Modifier
            .background(SynoColors.raised, CircleShape)
            .border(1.dp, SynoColors.line, CircleShape)
            .padding(horizontal = 20.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Dot(!notice.isError)
        Text(notice.text, style = mono(12, if (notice.isError) SynoColors.danger else SynoColors.text))
    }
}

private fun plural(n: Int, one: String, many: String) = "$n ${if (n == 1) one else many}"
