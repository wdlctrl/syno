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
import com.wdlctrl.syno.ui.theme.Inter
import com.wdlctrl.syno.ui.theme.JBMono
import com.wdlctrl.syno.ui.theme.SynoColors
import com.wdlctrl.syno.ui.theme.mono
import com.wdlctrl.syno.ui.theme.sans

@Composable
fun DeviceRow(
    name: String,
    platform: String,
    osVersion: String,
    appVersion: String,
    isConnected: Boolean,
    isSelected: Boolean,
    onClick: () -> Unit,
    onLongClick: (() -> Unit)? = null,
    onDelete: () -> Unit,
) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .background(SynoColors.bg)
            .padding(16.dp)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(onClick = onClick)
                .combinedClickable(
                    onLongClick = onLongClick,
                    onClick = onClick
                ),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = name,
                        fontFamily = Inter,
                        fontSize = 16.sp,
                        fontWeight = if (isSelected) FontWeight.Medium else FontWeight.Normal,
                        color = if (isSelected) SynoColors.accent_emerald else SynoColors.fg
                    )
                    Text(
                        text = platform.uppercase(),
                        fontFamily = JBMono,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Medium,
                        color = if (isConnected) SynoColors.accent_emerald else SynoColors.muted,
                        modifier = Modifier
                            .padding(horizontal = 8.dp, vertical = 2.dp)
                            .background(if (isConnected) Color(0xFF052E16) else SynoColors.fill)
                            .border(1.dp, if (isConnected) Color(0xFF064E20) else SynoColors.border, RoundedCornerShape(9999.dp))
                            .clip(RoundedCornerShape(9999.dp))
                    )
                }
                Text(
                    text = "$osVersion • $appVersion",
                    fontFamily = JBMono,
                    fontSize = 11.sp,
                    color = SynoColors.muted
                )
            }
            IconButton(onClick = onDelete) {
                Icon(
                    imageVector = Icons.Default.Delete,
                    contentDescription = "Remover",
                    tint = SynoColors.muted,
                    modifier = Modifier.size(24.dp).padding(8.dp)
                )
            }
        }
    }
}

@Composable
fun CapabilityRow(
    name: String,
    description: String,
    enabled: Boolean,
    available: Boolean,
    requiresElevated: Boolean,
    requiresAdb: Boolean,
    onToggle: (Boolean) -> Unit,
    badges: List<String> = emptyList(),
) {
    val isDisabled = !available
    val alpha = if (isDisabled) 0.4f else 1f

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(SynoColors.bg)
            .padding(16.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = name,
                    fontFamily = Inter,
                    fontSize = 16.sp,
                    fontWeight = if (enabled) FontWeight.Medium else FontWeight.Normal,
                    color = SynoColors.text.copy(alpha = alpha),
                    modifier = Modifier.weight(1f)
                )
                if (badges.isNotEmpty()) {
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        badges.forEach { badge ->
                            Text(
                                text = badge,
                                fontFamily = JBMono,
                                fontSize = 10.sp,
                                fontWeight = FontWeight.Medium,
                                color = when (badge) {
                                    "elevado" -> SynoColors.warn
                                    "adb" -> SynoColors.warn
                                    else -> SynoColors.accent_emerald
                                },
                                modifier = Modifier
                                    .padding(horizontal = 8.dp, vertical = 2.dp)
                                    .background(when (badge) {
                                        "elevado", "adb" -> Color(0xFF3F2A0A)
                                        else -> Color(0xFF052E16)
                                    })
                                    .border(1.dp, when (badge) {
                                        "elevado", "adb" -> Color(0xFF5C3A0C)
                                        else -> Color(0xFF064E20)
                                    }, RoundedCornerShape(9999.dp))
                                    .clip(RoundedCornerShape(9999.dp))
                            )
                        }
                    }
                }
            }
            if (!available) {
                Text(
                    text = "não suportado pelo outro dispositivo",
                    fontFamily = JBMono,
                    fontSize = 11.sp,
                    color = SynoColors.muted.copy(alpha = alpha)
                )
            } else {
                Text(
                    text = description,
                    fontFamily = JBMono,
                    fontSize = 11.sp,
                    color = SynoColors.muted.copy(alpha = alpha)
                )
            }
        }
        androidx.compose.material3.Switch(
            checked = enabled,
            onCheckedChange = if (!isDisabled) onToggle else null,
            enabled = !isDisabled,
            colors = androidx.compose.material3.SwitchDefaults.colors(
                checkedThumbColor = SynoColors.accent_emerald,
                checkedTrackColor = SynoColors.accent_emerald.copy(alpha = 0.3f),
                uncheckedThumbColor = SynoColors.text.copy(alpha = 0.3f),
                uncheckedTrackColor = SynoColors.border,
                disabledCheckedThumbColor = SynoColors.accent_emerald.copy(alpha = 0.4f),
                disabledCheckedTrackColor = SynoColors.accent_emerald.copy(alpha = 0.1f),
                disabledUncheckedThumbColor = SynoColors.text.copy(alpha = 0.1f),
                disabledUncheckedTrackColor = SynoColors.border.copy(alpha = 0.4f),
            )
        )
    }
}

@Composable
fun PairingScreen(
    onPairByQr: () -> Unit,
    onPairByCode: (String) -> Unit,
    onBack: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize(),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        androidx.compose.foundation.layout.Spacer(Modifier.height(60.dp))

        // QR Code placeholder
        Box(
            modifier = Modifier
                .size(280.dp)
                .background(SynoColors.surface)
                .border(1.dp, SynoColors.border, RoundedCornerShape(20.dp))
                .clip(RoundedCornerShape(20.dp))
        ) {
            Column(
                modifier = Modifier.fillMaxSize(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center
            ) {
                Icon(
                    imageVector = Icons.Default.QrCodeScanner,
                    contentDescription = "QR Code",
                    tint = SynoColors.muted,
                    modifier = Modifier.size(80.dp)
                )
                androidx.compose.foundation.layout.Spacer(Modifier.height(16.dp))
                Text(
                    text = "ESCANEAR QR CODE",
                    fontFamily = JBMono,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium,
                    color = SynoColors.muted
                )
            }
        }

        androidx.compose.foundation.layout.Spacer(Modifier.height(24.dp))

        Text(
            text = "aponte a câmera para o QR code no computador",
            fontFamily = JBMono,
            fontSize = 11.sp,
            color = SynoColors.muted,
            textAlign = androidx.compose.ui.text.TextAlign.Center,
            modifier = Modifier.padding(horizontal = 32.dp)
        )

        androidx.compose.foundation.layout.Spacer(Modifier.height(32.dp))

        // Code input
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(
                text = "ou digite o código de 6 dígitos",
                fontFamily = JBMono,
                fontSize = 11.sp,
                color = SynoColors.muted
            )
            androidx.compose.foundation.layout.Spacer(Modifier.height(16.dp))
            androidx.compose.material3.TextField(
                value = "",
                onValueChange = { },
                modifier = Modifier
                    .width(280.dp)
                    .background(SynoColors.field)
                    .border(1.dp, SynoColors.border, RoundedCornerShape(16.dp))
                    .clip(RoundedCornerShape(16.dp))
                    .padding(horizontal = 16.dp, vertical = 14.dp),
                singleLine = true,
                keyboardOptions = androidx.compose.ui.text.input.KeyboardOptions(
                    keyboardType = androidx.compose.ui.text.input.KeyboardType.Number,
                    imeAction = androidx.compose.ui.text.input.ImeAction.Done
                ),
                textStyle = androidx.compose.ui.text.TextStyle(
                    fontFamily = JBMono,
                    fontSize = 24.sp,
                    letterSpacing = 8.sp,
                    color = SynoColors.fg,
                    textAlign = androidx.compose.ui.text.TextAlign.Center
                ),
                colors = androidx.compose.material3.TextFieldDefaults.textFieldColors(
                    containerColor = Color.Transparent,
                    focusedContainerColor = Color.Transparent,
                    textColor = SynoColors.fg,
                    placeholderColor = SynoColors.muted,
                    cursorColor = SynoColors.accent_emerald,
                    unfocusedIndicatorColor = Color.Transparent,
                    focusedIndicatorColor = Color.Transparent,
                    disabledIndicatorColor = Color.Transparent,
                    errorIndicatorColor = Color.Transparent,
                ),
                placeholder = { Text(text = "• • • • • •", fontFamily = JBMono, fontSize = 24.sp, letterSpacing = 8.sp, color = SynoColors.muted, textAlign = androidx.compose.ui.text.TextAlign.Center) },
            )
        }

        androidx.compose.foundation.layout.Spacer(Modifier.height(32.dp))

        androidx.compose.material3.Button(
            onClick = { onPairByQr() },
            modifier = Modifier.width(280.dp).height(48.dp),
            colors = androidx.compose.material3.ButtonDefaults.buttonColors(
                containerColor = SynoColors.accent_emerald,
                contentColor = SynoColors.onAccent,
                disabledContainerColor = SynoColors.accent_emerald.copy(alpha = 0.4f),
            ),
            shape = RoundedCornerShape(12.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.Center,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Icon(Icons.Default.QrCodeScanner, contentDescription = null, tint = SynoColors.onAccent, modifier = Modifier.size(20.dp))
                androidx.compose.foundation.layout.Spacer(Modifier.width(8.dp))
                Text("ESCANEAR QR CODE", fontFamily = JBMono, fontSize = 11.sp, fontWeight = FontWeight.Medium)
            }
        }
    }
}

@Composable
fun Toast(message: String, type: ToastType = ToastType.Success) {
    val (bg, iconColor) = when (type) {
        ToastType.Success -> SynoColors.surface to SynoColors.accent_emerald
        ToastType.Error -> SynoColors.surface to SynoColors.dangerText
        ToastType.Warning -> SynoColors.surface to SynoColors.warn
    }

    Box(
        modifier = Modifier
            .padding(16.dp)
            .background(bg)
            .border(1.dp, SynoColors.border, RoundedCornerShape(9999.dp))
            .clip(RoundedCornerShape(9999.dp))
            .padding(horizontal = 20.dp, vertical = 12.dp)
            .align(Alignment.BottomCenter)
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            androidx.compose.foundation.Canvas(
                modifier = Modifier.size(6.dp),
                onDraw = {
                    drawCircle(color = iconColor, radius = 3.dp.toPx(), center = androidx.compose.ui.geometry.Offset(3.dp.toPx(), 3.dp.toPx()))
                }
            )
            Text(
                text = message,
                fontFamily = JBMono,
                fontSize = 12.sp,
                color = SynoColors.text
            )
        }
    }
}

enum class ToastType { Success, Error, Warning }