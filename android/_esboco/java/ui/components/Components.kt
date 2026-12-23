package com.wdlctrl.syno.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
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
import com.wdlctrl.syno.ui.theme.Inter
import com.wdlctrl.syno.ui.theme.JBMono
import com.wdlctrl.syno.ui.theme.SynoColors
import com.wdlctrl.syno.ui.theme.mono
import com.wdlctrl.syno.ui.theme.sans

@Composable
fun SynoCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    content: @Composable () -> Unit
) {
    val m = modifier
        .fillMaxWidth()
        .background(SynoColors.surface)
        .border(1.dp, SynoColors.border, RoundedCornerShape(20.dp))
        .clip(RoundedCornerShape(20.dp))
        .padding(16.dp)

    if (onClick != null) {
        Box(modifier = m
            .background(SynoColors.surface)
            .border(1.dp, SynoColors.border, RoundedCornerShape(20.dp))
            .clip(RoundedCornerShape(20.dp))
            .clickable(onClick = onClick)
            .padding(16.dp)
        ) {
            content()
        }
    } else {
        Box(modifier = m) {
            content()
        }
    }
}

@Composable
fun SynoButton(
    modifier: Modifier = Modifier,
    text: String,
    onClick: () -> Unit,
    variant: ButtonVariant = ButtonVariant.Primary,
    enabled: Boolean = true,
    icon: ImageVector? = null,
) {
    val (bgColor, textColor, borderColor) = when (variant) {
        ButtonVariant.Primary -> SynoColors.accent to SynoColors.onAccent to SynoColors.accent
        ButtonVariant.Secondary -> SynoColors.surface to SynoColors.text to SynoColors.border
        ButtonVariant.Danger -> SynoColors.danger to SynoColors.onDanger to SynoColors.danger
        ButtonVariant.Ghost -> Color.Transparent to SynoColors.text to Color.Transparent
    }

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(48.dp)
            .background(if (enabled) bgColor else bgColor.copy(alpha = 0.4f))
            .border(if (variant == ButtonVariant.Secondary) 1.dp else 0.dp, if (enabled) borderColor else borderColor.copy(alpha = 0.4f), RoundedCornerShape(12.dp))
            .clip(RoundedCornerShape(12.dp))
            .clickable(enabled = enabled, onClick = onClick)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically
        ) {
            icon?.let {
                Icon(imageVector = it, contentDescription = null, tint = textColor.copy(alpha = if (enabled) 1f else 0.4f), modifier = Modifier.size(20.dp))
                androidx.compose.foundation.layout.Spacer(Modifier.width(8.dp))
            }
            Text(
                text = text,
                fontFamily = JBMono,
                fontSize = 11.sp,
                fontWeight = FontWeight.Medium,
                color = textColor.copy(alpha = if (enabled) 1f else 0.4f)
            )
        }
    }
}

@Composable
fun SynoToggle(
    label: String,
    description: String? = null,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    badges: List<Badge> = emptyList(),
    enabled: Boolean = true,
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(16.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column {
            Text(
                text = label,
                fontFamily = Inter,
                fontSize = 15.sp,
                fontWeight = FontWeight.Normal,
                color = SynoColors.text.copy(alpha = if (enabled) 1f else 0.5f)
            )
            description?.let {
                Text(
                    text = it,
                    fontFamily = JBMono,
                    fontSize = 11.sp,
                    color = SynoColors.muted
                )
            }
            if (badges.isNotEmpty()) {
                Row(modifier = Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    badges.forEach { badge ->
                        SynoBadge(badge.text, badge.variant)
                    }
                }
            }
        }
        androidx.compose.material3.Switch(
            checked = checked,
            onCheckedChange = if (enabled) onCheckedChange else null,
            enabled = enabled,
            colors = androidx.compose.material3.SwitchDefaults.colors(
                checkedThumbColor = SynoColors.accent,
                checkedTrackColor = SynoColors.accent.copy(alpha = 0.3f),
                uncheckedThumbColor = SynoColors.text.copy(alpha = 0.3f),
                uncheckedTrackColor = SynoColors.border,
                disabledCheckedThumbColor = SynoColors.accent.copy(alpha = 0.4f),
                disabledCheckedTrackColor = SynoColors.accent.copy(alpha = 0.1f),
                disabledUncheckedThumbColor = SynoColors.text.copy(alpha = 0.1f),
                disabledUncheckedTrackColor = SynoColors.border.copy(alpha = 0.4f),
            )
        )
    }
}

@Composable
fun SynoBadge(text: String, variant: BadgeVariant = BadgeVariant.Default) {
    val (bg, textColor, border) = when (variant) {
        BadgeVariant.Default -> SynoColors.fill to SynoColors.secondary to SynoColors.border
        BadgeVariant.Active -> Color(0xFF052E16) to SynoColors.accent to Color(0xFF064E20)
        BadgeVariant.Warning -> Color(0xFF3F2A0A) to SynoColors.warn to Color(0xFF5C3A0C)
        BadgeVariant.Danger -> Color(0xFF3F0A0A) to SynoColors.dangerText to Color(0xFF5C0C0C)
    }

    Text(
        text = text,
        fontFamily = JBMono,
        fontSize = 10.sp,
        fontWeight = FontWeight.Medium,
        color = textColor,
        modifier = Modifier
            .padding(horizontal = 10.dp, vertical = 4.dp)
            .background(bg)
            .border(1.dp, border, RoundedCornerShape(9999.dp))
            .clip(RoundedCornerShape(9999.dp))
    )
}

enum class ButtonVariant { Primary, Secondary, Danger, Ghost }
enum class BadgeVariant { Default, Active, Warning, Danger }
data class Badge(val text: String, val variant: BadgeVariant = BadgeVariant.Default)

@Composable
fun SynoInput(
    modifier: Modifier = Modifier,
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    icon: ImageVector? = null,
    keyboardActions: androidx.compose.ui.platform.KeyboardActions? = null,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .background(SynoColors.field)
            .border(1.dp, SynoColors.border, RoundedCornerShape(16.dp))
            .clip(RoundedCornerShape(16.dp))
            .padding(horizontal = 14.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        icon?.let {
            Icon(imageVector = it, contentDescription = null, tint = SynoColors.accent_emerald, modifier = Modifier.size(20.dp))
            androidx.compose.foundation.layout.Spacer(Modifier.width(8.dp))
        }
        androidx.compose.material3.TextField(
            value = value,
            onValueChange = onValueChange,
            modifier = Modifier
                .fillMaxWidth()
                .background(Color.Transparent)
                .padding(start = if (icon != null) 0.dp else 0.dp),
            colors = androidx.compose.material3.TextFieldDefaults.textFieldColors(
                containerColor = Color.Transparent,
                focusedContainerColor = Color.Transparent,
                textColor = SynoColors.text,
                placeholderColor = SynoColors.muted,
                cursorColor = SynoColors.accent_emerald,
                unfocusedIndicatorColor = Color.Transparent,
                focusedIndicatorColor = Color.Transparent,
                disabledIndicatorColor = Color.Transparent,
                errorIndicatorColor = Color.Transparent,
            ),
            keyboardActions = keyboardActions,
            placeholder = { Text(text = placeholder, fontFamily = JBMono, fontSize = 13.sp, color = SynoColors.muted) },
            singleLine = true,
        )
    }
}

@Composable
fun PanoramaHeader(
    tabs: List<String>,
    selectedIndex: Int,
    onTabClick: (Int) -> Unit,
    offsets: List<Float>
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
    ) {
        androidx.compose.foundation.layout.Box(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
        ) {
            Row(
                modifier = Modifier
                    .offset(x = offsets[selectedIndex].dp)
                    .animateOffset(targetOffset = androidx.compose.ui.unit.IntOffset(offsets[selectedIndex].roundToInt(), 0), animationSpec = androidx.compose.animation.spring(spring = androidx.compose.animation.spring(stiffness = androidx.compose.animation.SpringStiffness.Low, dampingRatio = androidx.compose.animation.SpringDampingRatio.MediumBouncy))),
                horizontalArrangement = Arrangement.spacedBy(24.dp)
            ) {
                tabs.forEachIndexed { index, tab ->
                    Text(
                        text = tab,
                        fontFamily = Inter,
                        fontSize = 48.sp,
                        fontWeight = FontWeight.ExtraLight,
                        letterSpacing = (-0.04).em,
                        lineHeight = 1.sp,
                        color = if (index == selectedIndex) SynoColors.fg else Color(0xFF26262A),
                        modifier = Modifier
                            .fillMaxWidth()
                            .wrapContentWidth(Alignment.Start)
                            .clickable { onTabClick(index) }
                    )
                }
            }
        }
    }
}