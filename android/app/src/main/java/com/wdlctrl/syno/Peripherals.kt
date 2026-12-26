package com.wdlctrl.syno

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothClass
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbManager
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import android.util.Log
import androidx.core.content.ContextCompat
import com.wdlctrl.syno.ffi.Peripheral
import com.wdlctrl.syno.ffi.Peripherals

/** Avisos do sistema de que algo foi ligado ou desligado do telefone. */
val PERIPHERAL_CHANGES = IntentFilter().apply {
    addAction(BluetoothDevice.ACTION_ACL_CONNECTED)
    addAction(BluetoothDevice.ACTION_ACL_DISCONNECTED)
    addAction(BluetoothAdapter.ACTION_STATE_CHANGED)
    // Existe no sistema, mas sem constante pública.
    addAction("android.bluetooth.device.action.BATTERY_LEVEL_CHANGED")
    addAction(UsbManager.ACTION_USB_DEVICE_ATTACHED)
    addAction(UsbManager.ACTION_USB_DEVICE_DETACHED)
    addAction(Intent.ACTION_HEADSET_PLUG)
}

/** Antes do Android 12, a permissão vem com a instalação. */
fun canSeeBluetooth(context: Context): Boolean = Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
    ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED

/** O que está ligado ao telefone agora, por Bluetooth ou cabo. */
fun readPeripherals(context: Context): Peripherals {
    val granted = canSeeBluetooth(context)
    val bluetooth = if (granted) bluetooth(context) else emptyList()
    return Peripherals(bluetoothGranted = granted, items = bluetooth + wired(context) + usb(context))
}

@SuppressLint("MissingPermission") // Só é chamado com a permissão; se ela sair no meio, vem uma SecurityException.
private fun bluetooth(context: Context): List<Peripheral> = try {
    val manager = context.getSystemService(BluetoothManager::class.java)
    val adapter = manager?.adapter?.takeIf { it.isEnabled }
    val lowEnergy = adapter?.let { manager.getConnectedDevices(BluetoothProfile.GATT) }.orEmpty().toSet()
    adapter?.bondedDevices.orEmpty()
        .filter { it.hidden("isConnected") as? Boolean ?: (it in lowEnergy) }
        .map {
            Peripheral(
                name = (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) it.alias else null) ?: it.name ?: "Bluetooth",
                kind = kind(it),
                connection = "bluetooth",
                battery = (it.hidden("getBatteryLevel") as? Int)?.takeIf { level -> level in 0..100 }?.toUByte(),
            )
        }
        .sortedBy { it.name.lowercase() }
} catch (e: SecurityException) {
    Log.w("syno", "Bluetooth sem permissão", e)
    emptyList()
}

/** O Android não oferece estes dois a apps comuns, mas os deixa chamar. Nulo se um dia deixar de deixar. */
private fun BluetoothDevice.hidden(method: String): Any? = try {
    BluetoothDevice::class.java.getMethod(method).invoke(this)
} catch (e: ReflectiveOperationException) {
    Log.d("syno", "$method indisponível", e)
    null
}

/** Alguns fones não dizem o que são, mas anunciam os serviços de som e de chamada. */
@SuppressLint("MissingPermission")
private fun kind(device: BluetoothDevice): String {
    val declared = kind(device.bluetoothClass)
    if (declared != "other" && declared != "audio") return declared
    val services = device.uuids.orEmpty().map { it.uuid.toString().take(8).lowercase() }
    return when {
        // HFP e HSP: também atende chamadas.
        "0000111e" in services || "00001108" in services -> "headphones"
        "0000110b" in services -> "audio"
        else -> declared
    }
}

private fun kind(type: BluetoothClass?): String = when (type?.majorDeviceClass) {
    BluetoothClass.Device.Major.AUDIO_VIDEO -> when (type.deviceClass) {
        BluetoothClass.Device.AUDIO_VIDEO_LOUDSPEAKER,
        BluetoothClass.Device.AUDIO_VIDEO_PORTABLE_AUDIO,
        BluetoothClass.Device.AUDIO_VIDEO_HIFI_AUDIO -> "speaker"
        BluetoothClass.Device.AUDIO_VIDEO_CAR_AUDIO,
        BluetoothClass.Device.AUDIO_VIDEO_HANDSFREE -> "car"
        BluetoothClass.Device.AUDIO_VIDEO_HEADPHONES,
        BluetoothClass.Device.AUDIO_VIDEO_WEARABLE_HEADSET -> "headphones"
        else -> "audio"
    }
    BluetoothClass.Device.Major.WEARABLE -> "watch"
    BluetoothClass.Device.Major.COMPUTER -> "computer"
    BluetoothClass.Device.Major.PHONE -> "phone"
    // Bits 6 e 7: teclado e mouse; os de baixo, o tipo de controle.
    BluetoothClass.Device.Major.PERIPHERAL -> when {
        type.deviceClass and 0x40 != 0 -> "keyboard"
        type.deviceClass and 0x80 != 0 -> "mouse"
        type.deviceClass and 0x3C in listOf(0x04, 0x08) -> "gamepad"
        else -> "other"
    }
    else -> "other"
}

/** Fones no conector P2. Os de USB aparecem em [usb]. */
private fun wired(context: Context): List<Peripheral> =
    context.getSystemService(AudioManager::class.java).getDevices(AudioManager.GET_DEVICES_OUTPUTS)
        .filter { it.type == AudioDeviceInfo.TYPE_WIRED_HEADSET || it.type == AudioDeviceInfo.TYPE_WIRED_HEADPHONES }
        .take(1)
        .map { Peripheral(name = "Fone com fio", kind = "headphones", connection = "cable", battery = null) }

private fun usb(context: Context): List<Peripheral> =
    context.getSystemService(UsbManager::class.java)?.deviceList?.values.orEmpty()
        .map { Peripheral(name = it.productName?.trim().takeUnless(String?::isNullOrEmpty) ?: "Aparelho USB", kind = kind(it), connection = "usb", battery = null) }
        .sortedBy { it.name.lowercase() }

private fun kind(device: UsbDevice): String {
    // Quase todos deixam a classe para cada interface; um fone USB, por exemplo, também tem uma de botões.
    val interfaces = (0 until device.interfaceCount).map { device.getInterface(it) }
    val classes = interfaces.map { it.interfaceClass } + device.deviceClass
    return when {
        UsbConstants.USB_CLASS_HUB in classes -> "hub"
        UsbConstants.USB_CLASS_MASS_STORAGE in classes -> "storage"
        UsbConstants.USB_CLASS_VIDEO in classes -> "camera"
        UsbConstants.USB_CLASS_AUDIO in classes -> "audio"
        UsbConstants.USB_CLASS_PRINTER in classes -> "printer"
        interfaces.any { it.interfaceClass == UsbConstants.USB_CLASS_HID && it.interfaceProtocol == 1 } -> "keyboard"
        interfaces.any { it.interfaceClass == UsbConstants.USB_CLASS_HID && it.interfaceProtocol == 2 } -> "mouse"
        else -> "other"
    }
}
