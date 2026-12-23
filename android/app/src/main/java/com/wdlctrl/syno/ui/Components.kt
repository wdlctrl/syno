package com.wdlctrl.syno.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

@Composable
fun Dot(on: Boolean) {
    Box(Modifier.size(6.dp).background(if (on) SynoColors.accent else SynoColors.faint, CircleShape))
}

@Composable
fun Badge(text: String, active: Boolean) {
    Text(
        text,
        style = mono(10, if (active) SynoColors.accent else SynoColors.muted, FontWeight.Medium),
        modifier = Modifier
            .background(if (active) SynoColors.accentBg else SynoColors.fill, CircleShape)
            .border(1.dp, if (active) SynoColors.accentBorder else SynoColors.border, CircleShape)
            .padding(horizontal = 10.dp, vertical = 3.dp),
    )
}

@Composable
fun SynoCard(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .background(SynoColors.surface, RoundedCornerShape(20.dp))
            .border(1.dp, SynoColors.border, RoundedCornerShape(20.dp))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(title, style = sans(13, weight = FontWeight.Medium))
        content()
    }
}

@Composable
fun SynoButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, accent: Boolean = false) {
    Box(
        modifier
            .alpha(if (enabled) 1f else 0.4f)
            .clip(RoundedCornerShape(12.dp))
            .background(if (accent) SynoColors.accent else SynoColors.fg)
            .clickable(enabled = enabled, onClick = onClick)
            .height(48.dp)
            .padding(horizontal = 20.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, style = mono(12, SynoColors.bg, FontWeight.Medium))
    }
}

@Composable
fun SynoSwitch(checked: Boolean, onChange: (Boolean) -> Unit, enabled: Boolean = true) {
    Switch(
        checked = checked,
        onCheckedChange = onChange,
        enabled = enabled,
        colors = SwitchDefaults.colors(
            checkedThumbColor = SynoColors.fg,
            checkedTrackColor = SynoColors.accent,
            uncheckedThumbColor = SynoColors.muted,
            uncheckedTrackColor = SynoColors.fill,
            uncheckedBorderColor = SynoColors.border,
        ),
    )
}

@Composable
fun SynoIconButton(icon: Int, description: String, onClick: () -> Unit) {
    IconButton(onClick) {
        Icon(painterResource(icon), description, Modifier.size(22.dp), tint = SynoColors.muted)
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
            .background(SynoColors.field, RoundedCornerShape(14.dp))
            .border(1.dp, SynoColors.border, RoundedCornerShape(14.dp))
            .padding(horizontal = 14.dp, vertical = 14.dp),
        singleLine = true,
        textStyle = style,
        cursorBrush = SolidColor(SynoColors.accent),
        keyboardOptions = keyboardOptions,
        keyboardActions = keyboardActions,
        decorationBox = { field ->
            Box {
                if (value.isEmpty()) Text(placeholder, style = style.copy(color = SynoColors.faint), maxLines = 1, modifier = Modifier.fillMaxWidth())
                field()
            }
        },
    )
}
