package com.wdlctrl.syno.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.wdlctrl.syno.R
import merum.MerumClaro
import merum.MerumEscuro

enum class Look(val label: String) { ESCURO("escuro"), CLARO("claro"), SISTEMA("do sistema") }

/** As cores do merum no tema em uso; quem lê na tela é redesenhado quando ele muda. */
object SynoColors {
    private var current by mutableStateOf(MerumEscuro)
    val isLight get() = current === MerumClaro

    fun use(light: Boolean) {
        current = if (light) MerumClaro else MerumEscuro
    }

    val bg get() = current.bg
    val surface get() = current.surface
    val raised get() = current.raised
    val line get() = current.line
    val lineStrong get() = current.lineStrong
    val faint get() = current.faint
    val label get() = current.label
    val secondary get() = current.secondary
    val text get() = current.text
    val fg get() = current.fg
    val accent get() = current.accent
    val accentText get() = current.accentText
    val onAccent get() = current.onAccent
    val danger get() = current.danger
    val scrim get() = Color.Black.copy(alpha = if (isLight) 0.4f else 0.78f)
}

@OptIn(ExperimentalTextApi::class)
private fun variable(resource: Int, vararg weights: Int) = FontFamily(
    weights.map {
        Font(resource, FontWeight(it), variationSettings = FontVariation.Settings(FontVariation.weight(it)))
    }
)

val Inter = variable(R.font.inter, 200, 400, 500)
val JBMono = variable(R.font.jetbrains_mono, 400, 500)

fun mono(size: Int = 11, color: Color = SynoColors.label, weight: FontWeight = FontWeight.Normal) =
    TextStyle(fontFamily = JBMono, fontSize = size.sp, color = color, fontWeight = weight)

fun sans(size: Int = 15, color: Color = SynoColors.text, weight: FontWeight = FontWeight.Normal) =
    TextStyle(fontFamily = Inter, fontSize = size.sp, color = color, fontWeight = weight)

@Composable
fun SynoTheme(content: @Composable () -> Unit) {
    val base = if (SynoColors.isLight) lightColorScheme() else darkColorScheme()
    MaterialTheme(
        colorScheme = base.copy(
            primary = SynoColors.fg,
            onPrimary = SynoColors.bg,
            background = SynoColors.bg,
            surface = SynoColors.bg,
            onSurface = SynoColors.fg,
            outline = SynoColors.line,
        ),
        content = content,
    )
}
