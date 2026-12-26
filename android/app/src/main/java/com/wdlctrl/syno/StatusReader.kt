package com.wdlctrl.syno

import android.app.ActivityManager
import android.app.usage.StorageStatsManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.BatteryManager
import android.os.Build
import android.os.PowerManager
import android.os.storage.StorageManager
import com.wdlctrl.syno.ffi.Status

/** Lê o estado do aparelho mostrado no PC. Só o Bluetooth exige permissão; sem ela, fica de fora. Faz E/S. */
fun readStatus(context: Context): Status? {
    // O Android guarda o último aviso de bateria e o devolve na hora.
    val battery = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)) ?: return null
    val level = battery.batteryPercent() ?: return null
    val temperature = battery.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, Int.MIN_VALUE)

    val storage = context.getSystemService(StorageStatsManager::class.java)
    val memory = ActivityManager.MemoryInfo()
    context.getSystemService(ActivityManager::class.java).getMemoryInfo(memory)

    return Status(
        batteryLevel = level.toUByte(),
        charging = battery.isPlugged(),
        powerSaver = context.getSystemService(PowerManager::class.java).isPowerSaveMode,
        temperatureCelsius = temperature.takeIf { it != Int.MIN_VALUE }?.let { it / 10f },
        storageTotal = storage.getTotalBytes(StorageManager.UUID_DEFAULT).toULong(),
        storageFree = storage.getFreeBytes(StorageManager.UUID_DEFAULT).toULong(),
        memoryTotal = memory.totalMem.toULong(),
        memoryFree = memory.availMem.toULong(),
        wifiDbm = wifiSignal(context),
        peripherals = readPeripherals(context),
    )
}

fun Intent.batteryPercent(): Int? {
    val level = getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
    val scale = getIntExtra(BatteryManager.EXTRA_SCALE, -1)
    return if (level < 0 || scale <= 0) null else (level * 100 / scale).coerceIn(0, 100)
}

fun Intent.isPlugged(): Boolean = getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0

private fun wifiSignal(context: Context): Int? {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return null
    val connectivity = context.getSystemService(ConnectivityManager::class.java)
    val network = connectivity.getNetworkCapabilities(connectivity.activeNetwork) ?: return null
    if (!network.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)) return null
    return network.signalStrength.takeIf { it != NetworkCapabilities.SIGNAL_STRENGTH_UNSPECIFIED }
}
