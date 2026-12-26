package com.wdlctrl.syno

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.ClipboardManager
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.toArgb
import androidx.core.content.edit
import androidx.core.graphics.drawable.toDrawable
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import com.wdlctrl.syno.ui.Look
import com.wdlctrl.syno.ui.MainScreen
import com.wdlctrl.syno.ui.NEEDS_NOTIFICATION_ACCESS
import com.wdlctrl.syno.ui.ShelfActions
import com.wdlctrl.syno.ui.SynoColors
import com.wdlctrl.syno.ui.SynoTheme

class MainActivity : ComponentActivity() {
    private val askNotifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}

    private val askStorage = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { syno.refreshAccess() }

    private val askBluetooth = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        syno.refreshAccess()
        if (granted) syno.publishStatus()
        // Depois de duas recusas, o Android não pergunta mais: só nas informações do app.
        else if (Build.VERSION.SDK_INT >= 31 && !shouldShowRequestPermissionRationale(Manifest.permission.BLUETOOTH_CONNECT)) openAppInfo()
    }

    private val scanQr = registerForActivityResult(ScanContract()) { result ->
        result.contents?.let { syno.pair(it) }
    }

    private val pickFiles = registerForActivityResult(ActivityResultContracts.GetMultipleContents()) { uris ->
        if (uris.isNotEmpty()) syno.sendFiles(uris)
    }

    private val pickForShelf = registerForActivityResult(ActivityResultContracts.GetMultipleContents()) { uris ->
        if (uris.isNotEmpty()) syno.shelveFiles(uris)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null && Build.VERSION.SDK_INT >= 33) {
            askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
        val saved = Look.entries.find { it.name == preferences.getString("look", null) } ?: Look.ESCURO
        val night = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        // Antes da primeira tela, para a abertura já sair nas cores certas.
        applyLook(isLight(saved, night))
        setContent {
            val state by syno.state.collectAsStateWithLifecycle()
            var look by remember { mutableStateOf(saved) }
            val light = isLight(look, isSystemInDarkTheme())
            LaunchedEffect(light) { applyLook(light) }
            SynoTheme {
                MainScreen(
                    state = state,
                    notices = syno.notices,
                    onSelect = { syno.select(it) },
                    onRemove = { syno.remove(it) },
                    onToggle = { key, enabled ->
                        syno.setFeature(key, enabled)
                        if (key in NEEDS_NOTIFICATION_ACCESS && enabled && !state.notificationAccess) openNotificationAccess()
                        if (key == "FileManager" && enabled && !state.canBrowse) openFileAccess()
                    },
                    onOpenNotificationAccess = ::openNotificationAccess,
                    onOpenSilenceAccess = { startActivity(Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS)) },
                    onOpenFileAccess = ::openFileAccess,
                    onAskBluetooth = { if (Build.VERSION.SDK_INT >= 31) askBluetooth.launch(Manifest.permission.BLUETOOTH_CONNECT) },
                    onOpenAppInfo = ::openAppInfo,
                    onMuteApp = { id, muted -> syno.muteApp(id, muted) },
                    onSendClipboard = ::sendClipboard,
                    shelf = ShelfActions(
                        putClipboard = ::shelveClipboard,
                        putFiles = { pickForShelf.launch("*/*") },
                        copy = { syno.copyFromShelf(it) },
                        save = {
                            if (needsAccessToSave(this)) askStorage.launch(STORAGE_PERMISSIONS)
                            syno.saveFromShelf(it)
                        },
                        remove = { syno.unshelve(it.id) },
                    ),
                    onSendFiles = { pickFiles.launch("*/*") },
                    onCancelTransfer = { syno.cancelTransfer(it) },
                    onOpenPairing = { syno.openPairing() },
                    onClosePairing = { syno.closePairing() },
                    onPair = { syno.pair(it) },
                    onScanQr = ::openScanner,
                    look = look,
                    onLook = {
                        look = it
                        preferences.edit { putString("look", it.name) }
                    },
                )
            }
        }
    }

    private val preferences by lazy { getSharedPreferences("look", MODE_PRIVATE) }

    private fun isLight(look: Look, night: Boolean) = look == Look.CLARO || look == Look.SISTEMA && !night

    /** O fundo da janela aparece antes da primeira tela e ao abrir o teclado. */
    private fun applyLook(light: Boolean) {
        SynoColors.use(light)
        val transparent = android.graphics.Color.TRANSPARENT
        val style = if (light) SystemBarStyle.light(transparent, transparent) else SystemBarStyle.dark(transparent)
        enableEdgeToEdge(style, style)
        window.setBackgroundDrawable(SynoColors.bg.toArgb().toDrawable())
    }

    override fun onStart() {
        super.onStart()
        SynoService.start(this)
        syno.refreshAccess()
    }

    private fun openFileAccess() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return askStorage.launch(STORAGE_PERMISSIONS)
        val ours = Uri.fromParts("package", packageName, null)
        try {
            startActivity(Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, ours))
        } catch (e: ActivityNotFoundException) {
            // Alguns fabricantes só têm a lista com todos os apps.
            startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
        }
    }

    private fun openAppInfo() = startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))

    private fun openNotificationAccess() = startActivity(NotificationListener.settings(this))

    /** O Android só deixa ler o clipboard com o app em primeiro plano. */
    private fun sendClipboard() = withClipboard(syno::sendImage, syno::sendText)

    private fun shelveClipboard() = withClipboard({ syno.shelveFiles(listOf(it)) }, syno::shelveText)

    private fun withClipboard(onImage: (Uri) -> Unit, onText: (String) -> Unit) {
        val clip = getSystemService(ClipboardManager::class.java).primaryClip
        val uri = clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.uri
        if (uri != null && clip.description.hasMimeType("image/*")) return onImage(uri)
        val text = clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(this)?.toString()
        if (text.isNullOrEmpty()) syno.notify("clipboard vazio") else onText(text)
    }

    private fun openScanner() {
        scanQr.launch(
            ScanOptions()
                .setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                .setPrompt("aponte para o QR code no computador")
                .setBeepEnabled(false)
                .setOrientationLocked(false)
        )
    }
}
