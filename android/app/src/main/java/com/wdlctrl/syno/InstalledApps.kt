package com.wdlctrl.syno

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.util.Log
import androidx.core.graphics.drawable.toBitmap
import com.wdlctrl.syno.ffi.PhoneApp
import java.io.ByteArrayOutputStream

private const val ICON_SIZE = 96

/** Os apps que aparecem na tela inicial, sem os serviços internos do sistema. */
fun installedApps(context: Context): List<PhoneApp> {
    val packages = context.packageManager
    val launchers = packages.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)
    return launchers.distinctBy { it.activityInfo.packageName }.mapNotNull { launcher ->
        val name = launcher.activityInfo.packageName
        try {
            val info = packages.getPackageInfo(name, 0)
            PhoneApp(
                packageName = name,
                name = launcher.activityInfo.applicationInfo.loadLabel(packages).toString(),
                version = info.versionName.orEmpty(),
                icon = icon(packages, name),
                updatedMs = info.lastUpdateTime,
                installedMs = info.firstInstallTime,
            )
        } catch (e: PackageManager.NameNotFoundException) {
            // Desinstalado enquanto a lista era montada.
            Log.d("syno", "app sumiu", e)
            null
        }
    }
}

private fun icon(packages: PackageManager, name: String): ByteArray {
    val bitmap = packages.getApplicationIcon(name).toBitmap(ICON_SIZE, ICON_SIZE, Bitmap.Config.ARGB_8888)
    return ByteArrayOutputStream().apply { bitmap.compress(Bitmap.CompressFormat.PNG, 100, this) }.toByteArray()
}
