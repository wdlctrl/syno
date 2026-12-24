package com.wdlctrl.syno.ui

import android.text.format.DateUtils
import android.text.format.Formatter
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.wdlctrl.syno.R
import com.wdlctrl.syno.SynoState
import com.wdlctrl.syno.ffi.ShelfItem

class ShelfActions(
    val putClipboard: () -> Unit,
    val putFiles: () -> Unit,
    val copy: (ShelfItem) -> Unit,
    val save: (ShelfItem) -> Unit,
    val remove: (ShelfItem) -> Unit,
)

private val IMAGES = setOf("png", "jpg", "jpeg", "webp", "heic", "heif", "gif")

@Composable
fun Shelf(state: SynoState, query: String, actions: ShelfActions, onEnable: () -> Unit) {
    val feature = state.features.find { it.key == "Shelf" }
    if (feature?.enabled != true) {
        Column(
            Modifier.fillMaxSize().padding(horizontal = 32.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                if (feature?.available == true) "deixe textos e arquivos aqui e pegue depois, no PC ou no telefone"
                else "para usar a prateleira, pareie um PC com o syno atualizado",
                style = mono(13),
            )
            if (feature?.available == true) SynoButton("ligar", onEnable)
        }
        return
    }
    val items = state.shelf.filter { (it.name ?: it.text.orEmpty()).contains(query, ignoreCase = true) }
    LazyColumn(Modifier.fillMaxSize()) {
        item {
            Row(Modifier.fillMaxWidth().padding(20.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                SynoButton("deixar clipboard", actions.putClipboard)
                SynoButton("deixar arquivos", actions.putFiles)
            }
        }
        if (items.isEmpty()) item {
            Text(if (state.shelf.isEmpty()) "vazia" else "nada encontrado", style = mono(13), modifier = Modifier.padding(horizontal = 20.dp))
        }
        items(items, key = { it.id }) {
            ShelfRow(it, actions)
            HorizontalDivider(color = SynoColors.fill)
        }
    }
}

@Composable
private fun ShelfRow(item: ShelfItem, actions: ShelfActions) {
    val name = item.name
    val ready = name == null || item.path != null
    val info = listOfNotNull(
        item.from,
        DateUtils.getRelativeTimeSpanString(item.addedMs, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString(),
        name?.let { Formatter.formatShortFileSize(LocalContext.current, item.size.toLong()) },
        if (ready) null else "chegando…",
    ).joinToString(" • ")
    Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(name ?: item.text.orEmpty(), style = sans(15), maxLines = 3, overflow = TextOverflow.Ellipsis)
            Text(info, style = mono(), modifier = Modifier.padding(top = 4.dp))
            Row {
                val image = name?.substringAfterLast('.', "")?.lowercase() in IMAGES
                if (name == null || image) TextAction("copiar", ready) { actions.copy(item) }
                if (name != null) TextAction("salvar", ready) { actions.save(item) }
            }
        }
        SynoIconButton(R.drawable.ic_trash, "Tirar da prateleira", { actions.remove(item) })
    }
}

@Composable
private fun TextAction(text: String, enabled: Boolean, onClick: () -> Unit) {
    Text(
        text,
        style = mono(13, if (enabled) SynoColors.accent else SynoColors.faint),
        modifier = Modifier.clickable(enabled = enabled, onClick = onClick).padding(end = 20.dp, top = 14.dp, bottom = 14.dp),
    )
}
