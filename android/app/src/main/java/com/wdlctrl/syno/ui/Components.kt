package com.wdlctrl.syno.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val RADIUS = RoundedCornerShape(12.dp)

@Composable
fun Dot(on: Boolean) {
    Box(Modifier.size(6.dp).background(if (on) SynoColors.accent else SynoColors.lineStrong, CircleShape))
}

/** Uma ação curta entre colchetes. `now` marca a que importa agora: no máximo uma por seção. */
@Composable
fun Command(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, now: Boolean = false) {
    val color = if (!enabled) SynoColors.faint else if (now) SynoColors.accentText else SynoColors.secondary
    Box(
        modifier.heightIn(min = 44.dp).clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            // O leitor de tela diz só o verbo.
            .clearAndSetSemantics {
                contentDescription = text
                role = Role.Button
                if (enabled) onClick { onClick(); true } else disabled()
            }
            .padding(horizontal = 4.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text("[$text]", style = mono(11, color).copy(letterSpacing = 0.4.sp), maxLines = 1)
    }
}

@Composable
fun SynoSection(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(title.uppercase(), style = mono(11).copy(letterSpacing = 0.4.sp), modifier = Modifier.semantics { heading() })
        HorizontalDivider(color = SynoColors.raised)
        content()
    }
}

/** De dois a quatro valores curtos, todos à vista. */
@Composable
fun <T> SynoOptions(options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit) {
    Row(Modifier.fillMaxWidth().selectableGroup(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        options.forEach { (value, label) ->
            val on = value == selected
            Box(
                Modifier.weight(1f).height(44.dp).clip(RADIUS)
                    .background(if (on) SynoColors.text else Color.Transparent)
                    .border(1.dp, if (on) SynoColors.text else SynoColors.line, RADIUS)
                    .selectable(on, role = Role.RadioButton) { onSelect(value) },
                contentAlignment = Alignment.Center,
            ) {
                Text(label, style = sans(14, if (on) SynoColors.bg else SynoColors.secondary, if (on) FontWeight.Medium else FontWeight.Normal), maxLines = 1)
            }
        }
    }
}

@Composable
fun SynoButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true) {
    Box(
        modifier
            .clip(RADIUS)
            .background(if (enabled) SynoColors.fg else SynoColors.raised)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .height(48.dp)
            .padding(horizontal = 18.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, style = mono(13, if (enabled) SynoColors.bg else SynoColors.faint, FontWeight.Medium), maxLines = 1)
    }
}

@Composable
fun SynoSwitch(checked: Boolean, onChange: (Boolean) -> Unit, enabled: Boolean = true) {
    Switch(
        checked = checked,
        onCheckedChange = onChange,
        enabled = enabled,
        colors = SwitchDefaults.colors(
            checkedThumbColor = Color.White,
            checkedTrackColor = SynoColors.accent,
            uncheckedThumbColor = SynoColors.label,
            uncheckedTrackColor = SynoColors.raised,
            uncheckedBorderColor = SynoColors.line,
        ),
    )
}

@Composable
fun SynoIconButton(icon: Int, description: String, onClick: () -> Unit) {
    IconButton(onClick) {
        Icon(painterResource(icon), description, Modifier.size(22.dp), tint = SynoColors.label)
    }
}

@Composable
fun SynoInput(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    style: TextStyle = mono(13, SynoColors.fg),
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
) {
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier
            .background(SynoColors.surface, RADIUS)
            .border(1.dp, SynoColors.line, RADIUS)
            .padding(horizontal = 14.dp, vertical = 14.dp),
        singleLine = true,
        textStyle = style,
        cursorBrush = SolidColor(SynoColors.accent),
        keyboardOptions = keyboardOptions,
        keyboardActions = keyboardActions,
        decorationBox = { field ->
            Box {
                if (value.isEmpty()) Text(placeholder, style = style.copy(color = SynoColors.label), maxLines = 1, modifier = Modifier.fillMaxWidth())
                field()
            }
        },
    )
}
