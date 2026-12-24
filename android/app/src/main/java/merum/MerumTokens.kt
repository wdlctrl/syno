// Gerado por merum/fonte/gerar.py. Não edite aqui: mude a fonte e gere de novo.
package merum

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Immutable
data class MerumColors(
    val bg: Color,
    val surface: Color,
    val raised: Color,
    val line: Color,
    val lineStrong: Color,
    val faint: Color,
    val label: Color,
    val secondary: Color,
    val text: Color,
    val fg: Color,
    val accent: Color,
    val accentText: Color,
    val onAccent: Color,
    val warn: Color,
    val danger: Color,
    val ink: Color,
)

val MerumEscuro = MerumColors(
    bg = Color(0xFF000000),
    surface = Color(0xFF0C0C0E),
    raised = Color(0xFF18181B),
    line = Color(0xFF27272A),
    lineStrong = Color(0xFF71717A),
    faint = Color(0xFF52525B),
    label = Color(0xFF8A8A93),
    secondary = Color(0xFFA1A1AA),
    text = Color(0xFFF4F4F5),
    fg = Color(0xFFFFFFFF),
    accent = Color(0xFFFF5500),
    accentText = Color(0xFFFF7733),
    onAccent = Color(0xFF000000),
    warn = Color(0xFFF59E0B),
    danger = Color(0xFFF87171),
    ink = Color(0xFFF2F2F2),
)

val MerumClaro = MerumColors(
    bg = Color(0xFFFAFAFA),
    surface = Color(0xFFF1F1F3),
    raised = Color(0xFFEBEBEE),
    line = Color(0xFFD4D4D8),
    lineStrong = Color(0xFF71717A),
    faint = Color(0xFFA1A1AA),
    label = Color(0xFF63636B),
    secondary = Color(0xFF52525B),
    text = Color(0xFF18181B),
    fg = Color(0xFF09090B),
    accent = Color(0xFFFF5500),
    accentText = Color(0xFFBD3F00),
    onAccent = Color(0xFF000000),
    warn = Color(0xFFA94E08),
    danger = Color(0xFFC82121),
    ink = Color(0xFF09090B),
)

/** O ponto dos ícones: não muda com o destaque escolhido. */
val MerumBrand = Color(0xFFFF5500)

/** Destaques que a pessoa pode escolher. O laranja é o padrão. */
enum class MerumAccent(val main: Color, val textDark: Color, val textLight: Color) {
    LARANJA(Color(0xFFFF5500), Color(0xFFFF7733), Color(0xFFBD3F00)),
    ESMERALDA(Color(0xFF10B981), Color(0xFF34D399), Color(0xFF047857)),
    CIANO(Color(0xFF06B6D4), Color(0xFF22D3EE), Color(0xFF0E7490)),
    VIOLETA(Color(0xFF8B5CF6), Color(0xFFA78BFA), Color(0xFF7C3AED)),
    ROSA(Color(0xFFEC4899), Color(0xFFF472B6), Color(0xFFBE185D)),
}

object MerumSize {
    val space1 = 4.dp
    val space2 = 8.dp
    val space3 = 12.dp
    val space5 = 20.dp
    val space9 = 36.dp
    val touch = 44.dp
    val radiusCommand = 6.dp
    val radius = 12.dp
    val radiusPill = 999.dp
}

object MerumType {
    val panoramaSize = 53.sp
    val panoramaLine = 60.sp
    val panoramaSpacing = (-2.1).sp
    const val panoramaWeight = 200
    val panoramaOffSize = 30.sp
    val panoramaOffLine = 36.sp
    val panoramaOffSpacing = (-0.9).sp
    const val panoramaOffWeight = 200
    val titleSize = 24.sp
    val titleLine = 32.sp
    val titleSpacing = (-0.4).sp
    const val titleWeight = 300
    val bodySize = 15.sp
    val bodyLine = 22.sp
    val bodySpacing = (0).sp
    const val bodyWeight = 400
    val detailSize = 13.sp
    val detailLine = 19.sp
    val detailSpacing = (0).sp
    const val detailWeight = 400
    val consoleSize = 11.sp
    val consoleLine = 16.sp
    val consoleSpacing = (0.4).sp
    const val consoleWeight = 400
    val dataSize = 12.sp
    val dataLine = 18.sp
    val dataSpacing = (0).sp
    const val dataWeight = 400
    val promptSize = 14.sp
    val promptLine = 20.sp
    val promptSpacing = (0).sp
    const val promptWeight = 400
}
