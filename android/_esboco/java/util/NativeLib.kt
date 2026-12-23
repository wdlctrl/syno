package com.wdlctrl.syno.util

class NativeLib {
    companion object {
        init {
            System.loadLibrary("syno-native")
        }

        external fun createCore(): Long
        external fun destroyCore(handle: Long)
        external fun start(handle: Long)
        external fun stop(handle: Long)
        external fun pairByQr(handle: Long, qrData: ByteArray): ByteArray?
        external fun pairByCode(handle: Long, code: String): ByteArray?
        external fun getPairedDevices(handle: Long): Array<ByteArray>
        external fun removeDevice(handle: Long, deviceId: String)
        external fun toggleFeature(handle: Long, deviceId: String, capability: Int, enabled: Boolean)
        external fun sendClipboardText(handle: Long, deviceId: String, text: String)
    }
}