package com.wdlctrl.syno.ui

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.wdlctrl.syno.R
import com.wdlctrl.syno.SynoState
import com.wdlctrl.syno.ffi.Device

private const val SHELF_PREVIEW = 3

/** O PC escolhido, o que dá para mandar a ele e o que ainda falta liberar. */
@Composable
fun Home(
    state: SynoState,
    onSelect: (String) -> Unit,
    onRemove: (String) -> Unit,
    onPair: () -> Unit,
    onSendClipboard: () -> Unit,
    onSendFiles: () -> Unit,
    onOpenShelf: () -> Unit,
    onOpenSettings: () -> Unit,
) {
    val device = state.selected
    if (!state.loaded) return
    if (device == null) {
        Column(
            Modifier.fillMaxSize().padding(horizontal = 32.dp).navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(20.dp, Alignment.CenterVertically),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text("ligue este telefone ao seu PC", style = sans(20, SynoColors.secondary, FontWeight.Light))
            SynoButton("parear um PC", onPair)
        }
        return
    }
    val scroll = rememberScrollState()
    Column(
        Modifier.fillMaxSize().verticalScroll(scroll).padding(horizontal = 20.dp, vertical = 24.dp).navigationBarsPadding(),
        verticalArrangement = Arrangement.spacedBy(32.dp),
    ) {
        Hero(device)
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Tile("enviar o que copiei", R.drawable.ic_clipboard, onSendClipboard, Modifier.weight(1f), main = true)
            Tile("enviar arquivos", R.drawable.ic_file, onSendFiles, Modifier.weight(1f))
        }
        val missing = missing(state)
        if (missing.isNotEmpty()) SynoSection("falta liberar no Android") {
            missing.forEach { Text(it, style = sans(15)) }
            Command("abrir ajustes", onOpenSettings, Modifier.offset(x = (-4).dp), now = true)
        }
        if (state.shelf.isNotEmpty() && state.isOn("Shelf")) SynoSection("na prateleira") {
            state.shelf.take(SHELF_PREVIEW).forEach {
                Text(it.name ?: it.text.orEmpty().trim(), style = sans(15), maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            Command(if (state.shelf.size > SHELF_PREVIEW) "ver todos, ${state.shelf.size}" else "abrir", onOpenShelf, Modifier.offset(x = (-4).dp))
        }
        SynoSection("aparelhos") {
            state.devices.filter { it.id != device.id }.forEach { Other(it) { onSelect(it.id) } }
            Pairings(device, scroll, onPair) { onRemove(device.id) }
        }
    }
}

@Composable
private fun Hero(device: Device) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            device.name,
            style = sans(40, SynoColors.fg, FontWeight.ExtraLight).copy(letterSpacing = (-1.4).sp),
            maxLines = 2, overflow = TextOverflow.Ellipsis,
            modifier = Modifier.semantics { heading() },
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Dot(device.connected)
            Text(
                if (device.connected) "conectado" else "fora de alcance",
                style = mono(13, if (device.connected) SynoColors.accentText else SynoColors.secondary),
            )
        }
    }
}

@Composable
private fun Tile(label: String, icon: Int, onClick: () -> Unit, modifier: Modifier, main: Boolean = false) {
    val color = if (main) SynoColors.bg else SynoColors.text
    Column(
        modifier.clip(RoundedCornerShape(16.dp)).background(if (main) SynoColors.fg else SynoColors.raised)
            .clickable(role = Role.Button, onClick = onClick).heightIn(min = 116.dp).padding(16.dp),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Icon(painterResource(icon), null, Modifier.size(24.dp), tint = color)
        Spacer(Modifier.size(20.dp))
        Text(label, style = sans(16, color, FontWeight.Medium))
    }
}

@Composable
private fun Other(device: Device, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(role = Role.Button, onClickLabel = "trocar para ele", onClick = onClick).heightIn(min = 48.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Dot(device.connected)
        Text(device.name, style = sans(16), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
        Text(if (device.connected) "conectado" else "fora de alcance", style = mono())
    }
}

/** Desfazer pede confirmação: para voltar atrás é preciso parear de novo. */
@Composable
private fun Pairings(device: Device, scroll: ScrollState, onPair: () -> Unit, onRemove: () -> Unit) {
    var removing by remember(device.id) { mutableStateOf(false) }
    // A pergunta empurra os botões para baixo da tela.
    LaunchedEffect(removing, scroll.maxValue) { if (removing) scroll.animateScrollTo(scroll.maxValue) }
    if (removing) Text("desfazer o pareamento com ${device.name}? para usar de novo, será preciso parear", style = mono(12, SynoColors.secondary))
    Row(Modifier.offset(x = (-4).dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        if (removing) {
            Command("desfazer", { removing = false; onRemove() }, now = true)
            Command("voltar", { removing = false })
        } else {
            Command("parear outro", onPair)
            Command("desfazer pareamento", { removing = true })
        }
    }
}

private fun SynoState.isOn(key: String) = features.any { it.key == key && it.enabled }

/** Só o que faz falta a um recurso ligado. */
private fun missing(state: SynoState): List<String> = buildList {
    if (NEEDS_NOTIFICATION_ACCESS.any(state::isOn)) {
        if (!state.notificationAccess) add("acesso às notificações")
        else if (state.notificationsStuck) add("religar as notificações")
    }
    if (state.isOn("FileManager") && !state.canBrowse) add("acesso aos arquivos")
    if (state.isOn("PhoneControls") && !state.canSilence) add("silêncio pelo PC")
    if (state.isOn("Battery") && !state.canSeeBluetooth) add("ver o que está no Bluetooth")
}
