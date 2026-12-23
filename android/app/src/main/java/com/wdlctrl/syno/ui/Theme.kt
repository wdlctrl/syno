package com.wdlctrl.syno.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.wdlctrl.syno.R

object SynoColors {
    val bg = Color(0xFF000000)
    val surface = Color(0xFF0C0C0E)
    val sheet = Color(0xFF0E0E10)
    val field = Color(0xFF0D0D0F)
    val bar = Color(0xFF0B0B0D)
    val fill = Color(0xFF18181B)
    val border = Color(0xFF26262A)
    val faint = Color(0xFF52525B)
    val muted = Color(0xFF71717A)
    val text = Color(0xFFF4F4F5)
    val fg = Color(0xFFFFFFFF)
    val accent = Color(0xFF10B981)
    val accentBg = Color(0xFF052E16)
    val accentBorder = Color(0xFF064E20)
    val dangerText = Color(0xFFF87171)
}

@OptIn(ExperimentalTextApi::class)
private fun variable(resource: Int, vararg weights: Int) = FontFamily(
    weights.map {
        Font(resource, FontWeight(it), variationSettings = FontVariation.Settings(FontVariation.weight(it)))
    }
)

val Inter = variable(R.font.inter, 200, 400, 500)
val JBMono = variable(R.font.jetbrains_mono, 400, 500)

fun mono(size: Int = 11, color: Color = SynoColors.muted, weight: FontWeight = FontWeight.Normal) =
    TextStyle(fontFamily = JBMono, fontSize = size.sp, color = color, fontWeight = weight)

fun sans(size: Int = 15, color: Color = SynoColors.text, weight: FontWeight = FontWeight.Normal) =
    TextStyle(fontFamily = Inter, fontSize = size.sp, color = color, fontWeight = weight)

@Composable
fun SynoTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = SynoColors.accent,
            onPrimary = SynoColors.bg,
            background = SynoColors.bg,
            surface = SynoColors.bg,
            onSurface = SynoColors.fg,
            outline = SynoColors.border,
        ),
        content = content,
    )
}
