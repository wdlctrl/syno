package com.wdlctrl.syno.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

@Immutable
data class SynoColors(
    val isLight: Boolean,
    val bg: Color,
    val surface: Color,
    val surfaceVariant: Color,
    val sheet: Color,
    val sheetBorder: Color,
    val field: Color,
    val bar: Color,
    val scrim: Color,
    val well: Color,
    val fill: Color,
    val border: Color,
    val borderStrong: Color,
    val faint: Color,
    val muted: Color,
    val secondary: Color,
    val body: Color,
    val soft: Color,
    val text: Color,
    val fg: Color,
    val onFg: Color,
    val warn: Color,
    val dangerText: Color,
)

val DarkSynoColors = SynoColors(
    isLight = false,
    bg = Color(0xFF000000),
    surface = Color(0xFF0C0C0E),
    surfaceVariant = Color(0xFF161616),
    sheet = Color(0xFF0E0E10),
    sheetBorder = Color(0xFF26262A),
    field = Color(0xFF0D0D0F),
    bar = Color(0xFF0B0B0D),
    scrim = Color(0xC7000000),
    well = Color(0xFF09090B),
    fill = Color(0xFF18181B),
    border = Color(0xFF26262A),
    borderStrong = Color(0xFF3F3F46),
    faint = Color(0xFF52525B),
    muted = Color(0xFF71717A),
    secondary = Color(0xFFA1A1AA),
    body = Color(0xFFD4D4D8),
    soft = Color(0xFFE4E4E7),
    text = Color(0xFFF4F4F5),
    fg = Color(0xFFFFFFFF),
    onFg = Color(0xFF000000),
    warn = Color(0xFFF59E0B),
    dangerText = Color(0xFFF87171),
)

val LightSynoColors = SynoColors(
    isLight = true,
    bg = Color(0xFFFAFAFA),
    surface = Color(0xFFF1F1F3),
    surfaceVariant = Color(0xFFEBEBEE),
    sheet = Color(0xFFFFFFFF),
    sheetBorder = Color(0xFFE4E4E7),
    field = Color(0xFFF4F4F5),
    bar = Color(0xFFF4F4F5),
    scrim = Color(0x7318181B),
    well = Color(0xFFF4F4F5),
    fill = Color(0xFFEBEBEE),
    border = Color(0xFFD4D4D8),
    borderStrong = Color(0xFFA1A1AA),
    faint = Color(0xFFA1A1AA),
    muted = Color(0xFF71717A),
    secondary = Color(0xFF52525B),
    body = Color(0xFF3F3F46),
    soft = Color(0xFF27272A),
    text = Color(0xFF18181B),
    fg = Color(0xFF09090B),
    onFg = Color(0xFFFFFFFF),
    warn = Color(0xFFB45309),
    dangerText = Color(0xFFDC2626),
)

val LocalSynoColors = staticCompositionLocalOf { DarkSynoColors }

object SynoColors {
    @Composable @ReadOnlyComposable
    private val colors: SynoColors = LocalSynoColors.current

    val isLight: Boolean @Composable @ReadOnlyComposable get() = colors.isLight
    val bg: Color @Composable @ReadOnlyComposable get() = colors.bg
    val surface: Color @Composable @ReadOnlyComposable get() = colors.surface
    val surfaceVariant: Color @Composable @ReadOnlyComposable get() = colors.surfaceVariant
    val sheet: Color @Composable @ReadOnlyComposable get() = colors.sheet
    val sheetBorder: Color @Composable @ReadOnlyComposable get() = colors.sheetBorder
    val field: Color @Composable @ReadOnlyComposable get() = colors.field
    val bar: Color @Composable @ReadOnlyComposable get() = colors.bar
    val scrim: Color @Composable @ReadOnlyComposable get() = colors.scrim
    val well: Color @Composable @ReadOnlyComposable get() = colors.well
    val fill: Color @Composable @ReadOnlyComposable get() = colors.fill
    val border: Color @Composable @ReadOnlyComposable get() = colors.border
    val borderStrong: Color @Composable @ReadOnlyComposable get() = colors.borderStrong
    val faint: Color @Composable @ReadOnlyComposable get() = colors.faint
    val muted: Color @Composable @ReadOnlyComposable get() = colors.muted
    val secondary: Color @Composable @ReadOnlyComposable get() = colors.secondary
    val body: Color @Composable @ReadOnlyComposable get() = colors.body
    val soft: Color @Composable @ReadOnlyComposable get() = colors.soft
    val text: Color @Composable @ReadOnlyComposable get() = colors.text
    val fg: Color @Composable @ReadOnlyComposable get() = colors.fg
    val onFg: Color @Composable @ReadOnlyComposable get() = colors.onFg
    val warn: Color @Composable @ReadOnlyComposable get() = colors.warn
    val dangerText: Color @Composable @ReadOnlyComposable get() = colors.dangerText

    val danger = Color(0xFFDC2626)
    val onDanger = Color(0xFFFFFFFF)

    val accent = Color(0xFF10B981)
    val accentDark = Color(0xFF059669)
    val accentText: Color @Composable @ReadOnlyComposable get() = if (isLight) Color(0xFF059669) else Color(0xFF34D399)
    val onAccent = Color(0xFF000000)
}

val Inter = FontFamily(
    Font(androidx.compose.ui.res.font.R.font.inter_200, FontWeight.ExtraLight),
    Font(androidx.compose.ui.res.font.R.font.inter_300, FontWeight.Light),
    Font(androidx.compose.ui.res.font.R.font.inter_400, FontWeight.Normal),
    Font(androidx.compose.ui.res.font.R.font.inter_500, FontWeight.Medium),
    Font(androidx.compose.ui.res.font.R.font.inter_600, FontWeight.SemiBold),
)

val JBMono = FontFamily(
    Font(androidx.compose.ui.res.font.R.font.jbmono_400, FontWeight.Normal),
    Font(androidx.compose.ui.res.font.R.font.jbmono_500, FontWeight.Medium),
)

@Composable
@ReadOnlyComposable
fun mono(size: Int = 11, color: Color = SynoColors.muted, weight: FontWeight = FontWeight.Normal) =
    TextStyle(fontFamily = JBMono, fontSize = size.sp, color = color, fontWeight = weight)

@Composable
@ReadOnlyComposable
fun sans(size: Int = 15, color: Color = SynoColors.text, weight: FontWeight = FontWeight.Normal) =
    TextStyle(fontFamily = Inter, fontSize = size.sp, color = color, fontWeight = weight)

@Composable
fun SynoTheme(
    light: Boolean = false,
    content: @Composable () -> Unit
) {
    val colors = if (light) LightSynoColors else DarkSynoColors
    val scheme = if (light) {
        lightColorScheme(
            primary = colors.fg,
            onPrimary = colors.onFg,
            secondary = SynoColors.accent,
            background = colors.bg,
            surface = colors.bg,
            onBackground = colors.fg,
            onSurface = colors.fg,
            outline = colors.border,
        )
    } else {
        darkColorScheme(
            primary = colors.fg,
            onPrimary = colors.onFg,
            secondary = SynoColors.accent,
            background = colors.bg,
            surface = colors.bg,
            onBackground = colors.fg,
            onSurface = colors.fg,
            outline = colors.border,
        )
    }
    CompositionLocalProvider(LocalSynoColors provides colors) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}

@Composable
fun SynoDark(content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalSynoColors provides DarkSynoColors) {
        MaterialTheme(
            colorScheme = darkColorScheme(
                primary = DarkSynoColors.fg,
                onPrimary = DarkSynoColors.onFg,
                secondary = SynoColors.accent,
                background = DarkSynoColors.bg,
                surface = DarkSynoColors.bg,
                onBackground = DarkSynoColors.fg,
                onSurface = DarkSynoColors.fg,
                outline = DarkSynoColors.border,
            ),
            content = content,
        )
    }
}