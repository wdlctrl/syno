package com.wdlctrl.syno.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.wdlctrl.syno.ui.components.*
import com.wdlctrl.syno.ui.theme.Inter
import com.wdlctrl.syno.ui.theme.JBMono
import com.wdlctrl.syno.ui.theme.SynoColors
import com.wdlctrl.syno.ui.theme.mono
import com.wdlctrl.syno.ui.theme.sans

@Composable
fun MainScreen(
    devices: List<DeviceModel> = emptyList(),
    selectedDevice: DeviceModel? = null,
    onDeviceClick: (DeviceModel) -> Unit = {},
    onDeviceLongClick: (DeviceModel) -> Unit = {},
    onDeviceDelete: (DeviceModel) -> Unit = {},
    onPairClick: () -> Unit = {},
    onSendClipboard: () -> Unit = {},
    capabilityStates: Map<String, CapabilityState> = emptyMap(),
    onCapabilityToggle: (String, Boolean) -> Unit = { _, _ -> },
) {
    var currentTab by remember { mutableStateOf(0) }
    var searchQuery by remember { mutableStateOf("") }
    var showPairing by remember { mutableStateOf(false) }
    var toast by remember { mutableStateOf<ToastData?>(null) }

    val tabs = listOf("dispositivos", "recursos", "arquivos", "ajustes")
    val offsets = listOf(0f, -160f, -320f, -480f)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(SynoColors.bg_pure)
    ) {
        Column(
            modifier = Modifier.fillMaxSize(),
            verticalArrangement = Arrangement.spacedBy(0.dp)
        ) {
            // Status Bar
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(48.dp)
                    .padding(horizontal = 24.dp, vertical = 12.dp),
                contentAlignment = Alignment.Center
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            modifier = Modifier
                                .size(6.dp)
                                .background(if (selectedDevice != null) SynoColors.accent_emerald else SynoColors.muted)
                                .clip(androidx.compose.foundation.shape.CircleShape)
                        )
                        Text(
                            text = "${devices.size} dispositivo${if (devices.size != 1) "s" else ""} pareado${if (devices.size != 1) "s" else ""}",
                            fontFamily = JBMono,
                            fontSize = 11.sp,
                            color = SynoColors.muted
                        )
                    }
                    Text(
                        text = java.time.LocalTime.now().format(java.time.format.DateTimeFormatter.ofPattern("HH:mm")),
                        fontFamily = JBMono,
                        fontSize = 11.sp,
                        color = SynoColors.muted
                    )
                }
            }

            // Search Bar
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp, vertical = 8.dp)
            ) {
                SynoInput(
                    value = searchQuery,
                    onValueChange = { searchQuery = it },
                    placeholder = "filtrar dispositivos, recursos...",
                    icon = Icons.Default.Search
                )
            }

            // Panorama Header
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp, vertical = 8.dp)
            ) {
                Row(
                    modifier = Modifier
                        .offset(x = offsets[currentTab].dp)
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                        tabs.forEachIndexed { index, tab ->
                            Text(
                                text = tab,
                                fontFamily = Inter,
                                fontSize = 48.sp,
                                fontWeight = FontWeight.ExtraLight,
                                letterSpacing = (-0.04).em,
                                lineHeight = 1.sp,
                                color = if (index == currentTab) SynoColors.fg else Color(0xFF26262A),
                                modifier = Modifier
                                    .wrapContentWidth(Alignment.Start)
                                    .clickable { currentTab = index }
                            )
                        }
                    }
                }
            }

            // Context info & batch button
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp, vertical = 8.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = when (currentTab) {
                            0 -> "${devices.size} dispositivo${if (devices.size != 1) "s" else ""}"
                            1 -> if (selectedDevice != null) "${capabilityStates.size} recursos" else "selecione um dispositivo"
                            2 -> "armazenamento do telefone"
                            else -> "configurações"
                        },
                        fontFamily = JBMono,
                        fontSize = 11.sp,
                        color = SynoColors.muted
                    )
                }
            }

            // Content
            Column(modifier = Modifier.fillMaxSize().weight(1f)) {
                when (currentTab) {
                    0 -> DevicesTab(
                        devices = devices.filter { searchQuery.isBlank() || it.name.lowercase().contains(searchQuery.lowercase()) },
                        selectedDevice = selectedDevice,
                        onDeviceClick = onDeviceClick,
                        onDeviceLongClick = onDeviceLongClick,
                        onDeviceDelete = onDeviceDelete,
                    )
                    1 -> FeaturesTab(
                        device = selectedDevice,
                        capabilityStates = capabilityStates,
                        onCapabilityToggle = onCapabilityToggle,
                    )
                    2 -> FilesTab()
                    3 -> SettingsTab()
                }
            }

            // Mini Status Bar
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(SynoColors.bar.copy(alpha = 0.95f))
                    .border(1.dp, SynoColors.border, RoundedCornerShape(topStart = 0.dp, topEnd = 0.dp, bottomStart = 0.dp, bottomEnd = 0.dp))
                    .padding(horizontal = 20.dp, vertical = 12.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = if (selectedDevice != null) "conectado" else "desconectado",
                            fontFamily = JBMono,
                            fontSize = 11.sp,
                            color = SynoColors.muted
                        )
                        Box(
                            modifier = Modifier
                                .size(6.dp)
                                .background(if (selectedDevice != null) SynoColors.accent_emerald else SynoColors.muted)
                                .clip(androidx.compose.foundation.shape.CircleShape)
                        )
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        IconButton(onClick = onPairClick) {
                            Icon(Icons.Default.QrCodeScanner, contentDescription = "Parear", tint = SynoColors.muted, modifier = Modifier.size(24.dp))
                        }
                        IconButton(onClick = onSendClipboard) {
                            Icon(Icons.Default.Add, contentDescription = "Enviar clipboard", tint = SynoColors.muted, modifier = Modifier.size(24.dp))
                        }
                    }
                }
            }
        }

        // Pairing Modal
        if (showPairing) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(SynoColors.scrim)
                    .clickable { showPairing = false },
                contentAlignment = Alignment.BottomCenter
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(SynoColors.sheet)
                        .border(1.dp, SynoColors.sheetBorder, RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp))
                        .clip(RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp))
                        .padding(bottom = 32.dp)
                ) {
                    Box(modifier = Modifier.fillMaxWidth().width(40.dp).height(4.dp).align(Alignment.CenterHorizontally).padding(top = 16.dp).background(SynoColors.muted).clip(androidx.compose.foundation.shape.RoundedCornerShape(2.dp)))
                    
                    PairingScreen(
                        onPairByQr = { },
                        onPairByCode = { },
                        onBack = { showPairing = false }
                    )
                }
            }
        }

        // Toast
        toast?.let { t ->
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(top = 80.dp, horizontal = 20.dp)
                    .align(Alignment.TopCenter)
            ) {
                Toast(t.message, t.type)
            }
        }
    }
}

@Composable
fun DevicesTab(
    devices: List<DeviceModel>,
    selectedDevice: DeviceModel?,
    onDeviceClick: (DeviceModel) -> Unit,
    onDeviceLongClick: (DeviceModel) -> Unit,
    onDeviceDelete: (DeviceModel) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        if (devices.isEmpty()) {
            Box(
                modifier = Modifier.fillMaxSize(),
                contentAlignment = Alignment.Center
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(text = "nenhum dispositivo pareado", fontFamily = JBMono, fontSize = 13.sp, color = SynoColors.muted)
                    androidx.compose.foundation.layout.Spacer(Modifier.height(16.dp))
                    SynoButton(text = "parear novo dispositivo", onClick = { /* handled by parent */ }, variant = ButtonVariant.Primary)
                }
            }
        } else {
            devices.forEach { device ->
                DeviceRow(
                    name = device.name,
                    platform = device.platform,
                    osVersion = device.osVersion,
                    appVersion = device.appVersion,
                    isConnected = device.isConnected,
                    isSelected = selectedDevice?.id == device.id,
                    onClick = { onDeviceClick(device) },
                    onLongClick = { onDeviceLongClick(device) },
                    onDelete = { onDeviceDelete(device) },
                )
            }
        }
    }
}

@Composable
fun FeaturesTab(
    device: DeviceModel?,
    capabilityStates: Map<String, CapabilityState>,
    onCapabilityToggle: (String, Boolean) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        if (device == null) {
            Box(
                modifier = Modifier.fillMaxSize(),
                contentAlignment = Alignment.Center
            ) {
                Text(text = "selecione um dispositivo", fontFamily = JBMono, fontSize = 13.sp, color = SynoColors.muted)
            }
        } else {
            capabilityStates.toList().forEach { (cap, state) ->
                val badges = mutableListOf<String>()
                if (state.requiresElevated) badges.add("elevado")
                if (state.requiresAdb) badges.add("adb")

                CapabilityRow(
                    name = getCapabilityLabel(cap),
                    description = if (state.available) "disponível" else "não suportado pelo outro dispositivo",
                    enabled = state.enabled,
                    available = state.available,
                    requiresElevated = state.requiresElevated,
                    requiresAdb = state.requiresAdb,
                    onToggle = { onCapabilityToggle(cap, it) },
                    badges = badges,
                )
            }
        }
    }
}

@Composable
fun FilesTab() {
    Box(
        modifier = Modifier.fillMaxSize(),
        contentAlignment = Alignment.Center
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(text = "navegação de arquivos", fontFamily = JBMono, fontSize = 13.sp, color = SynoColors.muted)
            Text(text = "em desenvolvimento", fontFamily = JBMono, fontSize = 11.sp, color = SynoColors.faint)
        }
    }
}

@Composable
fun SettingsTab() {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)
    ) {
        SynoCard {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Text(text = "geral", fontFamily = Inter, fontSize = 13.sp, fontWeight = FontWeight.Medium, color = SynoColors.text)
                SynoToggle(
                    label = "iniciar minimizado na bandeja",
                    description = "iniciar na bandeja do sistema",
                    checked = false,
                    onCheckedChange = { }
                )
                SynoToggle(
                    label = "verificar atualizações automaticamente",
                    description = "verificar no GitHub Releases",
                    checked = true,
                    onCheckedChange = { }
                )
                SynoToggle(
                    label = "enviar relatórios de erro anônimos",
                    description = "ajuda a melhorar o syno",
                    checked = false,
                    onCheckedChange = { }
                )
            }
        }

        SynoCard {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Text(text = "privacidade", fontFamily = Inter, fontSize = 13.sp, fontWeight = FontWeight.Medium, color = SynoColors.text)
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf(
                        "conexões locais apenas (LAN/USB)",
                        "criptografia de ponta a ponta (TLS 1.3)",
                        "nenhuma conta ou nuvem necessária",
                        "chaves protegidas pelo DPAPI/Keystore"
                    ).forEach { item ->
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                            Box(modifier = Modifier.size(4.dp).background(SynoColors.accent_emerald).clip(androidx.compose.foundation.shape.CircleShape))
                            Text(text = item, fontFamily = JBMono, fontSize = 11.sp, color = SynoColors.muted)
                        }
                    }
                }
            }
        }

        SynoCard {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Text(text = "sobre", fontFamily = Inter, fontSize = 13.sp, fontWeight = FontWeight.Medium, color = SynoColors.text)
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(
                        "versão" to "0.1.0",
                        "core" to "rust + iroh/quinn",
                        "protocolo" to "QUIC + CBOR",
                        "licença" to "MPL-2.0 / GPL-3.0"
                    ).forEach { (k, v) ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(text = k, fontFamily = JBMono, fontSize = 11.sp, color = SynoColors.muted)
                            Text(text = v, fontFamily = JBMono, fontSize = 11.sp, color = SynoColors.text)
                        }
                    }
                }
            }
        }
    }
}

data class DeviceModel(
    val id: String,
    val name: String,
    val platform: String,
    val osVersion: String,
    val appVersion: String,
    val isConnected: Boolean = false,
)

data class CapabilityState(
    val enabled: Boolean,
    val available: Boolean,
    val allowed: Boolean,
    val mutual: Boolean,
    val requiresElevated: Boolean,
    val requiresAdb: Boolean,
)

data class ToastData(
    val message: String,
    val type: ToastType = ToastType.Success
)

fun getCapabilityLabel(cap: String): String {
    return when (cap) {
        "ClipboardText" -> "Clipboard (texto)"
        "ClipboardImage" -> "Clipboard (imagem)"
        "ClipboardHistory" -> "Histórico do clipboard"
        "FileTransfer" -> "Transferência de arquivos"
        "FileManager" -> "Gerenciador de arquivos"
        "SyncedFolders" -> "Pastas sincronizadas"
        "Notifications" -> "Notificações"
        "NotificationReply" -> "Responder notificações"
        "NotificationActions" -> "Ações de notificação"
        "Calls" -> "Chamadas"
        "CallHistory" -> "Histórico de chamadas"
        "Messages" -> "Mensagens (SMS/RCS)"
        "MessagesSend" -> "Enviar mensagens"
        "MessagesMms" -> "MMS"
        "ScreenMirroring" -> "Espelhamento de tela"
        "ScreenRecording" -> "Gravação de tela"
        "PhoneApps" -> "Apps do telefone no PC"
        "KeyboardInput" -> "Teclado do PC no telefone"
        "TouchInput" -> "Toque real no telefone"
        "PhoneControls" -> "Controles do telefone"
        "Touchpad" -> "Touchpad"
        "AirMouse" -> "Air Mouse"
        "Keyboard" -> "Teclado"
        "VoiceTyping" -> "Ditado de voz"
        "PresentationRemote" -> "Controle de apresentação"
        "Deck" -> "Deck (Stream Deck)"
        "PcFileBrowser" -> "Navegador de arquivos do PC"
        "PcLock" -> "Bloquear PC"
        "PcSleep" -> "Suspender PC"
        "PcWake" -> "Acordar PC (WoL)"
        "Webcam" -> "Webcam do telefone"
        "PhotoScan" -> "Foto e escaneamento"
        "PhoneSpeaker" -> "Telefone como caixa de som"
        "PhoneMic" -> "Telefone como microfone"
        "PcAudioToPhone" -> "Áudio do PC no telefone"
        "MediaControls" -> "Controles de mídia"
        "Battery" -> "Bateria"
        "FindDevice" -> "Encontrar dispositivo"
        "Timeline" -> "Linha do tempo"
        "CommandPalette" -> "Paleta de comandos"
        "Shelf" -> "Prateleira (clipboard)"
        "ConnectionDoctor" -> "Diagnóstico de conexão"
        else -> cap
    }
}