package com.wdlctrl.syno

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** Religa a conexão quando o telefone liga ou o app é atualizado, a menos que o usuário a tenha desligado. */
class StartReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED && intent.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        if (!SynoService.wasTurnedOff(context)) SynoService.start(context)
    }
}
