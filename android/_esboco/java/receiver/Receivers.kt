package com.wdlctrl.syno.receiver

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_BOOT_COMPLETED) {
            Log.d("Syno", "Boot completed, starting services")
            // Start foreground service
            // context.startForegroundService(Intent(context, SynoForegroundService::class.java))
        }
    }
}

class SmsReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == "android.provider.Telephony.SMS_RECEIVED") {
            // Extract SMS and forward to paired devices
            // SynoCore.sendMessage(...)
        }
    }
}

class CallReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == "android.intent.action.PHONE_STATE") {
            val state = intent.getStringExtra(android.telephony.TelephonyManager.EXTRA_STATE)
            val number = intent.getStringExtra(android.telephony.TelephonyManager.EXTRA_INCOMING_NUMBER)
            // Forward call state to paired devices
            // SynoCore.sendCallState(...)
        }
    }
}