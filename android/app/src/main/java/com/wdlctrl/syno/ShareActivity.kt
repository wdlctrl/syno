package com.wdlctrl.syno

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.widget.Toast
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/** Recebe texto do menu Compartilhar e envia ao dispositivo selecionado. */
class ShareActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val text = intent.takeIf { it.action == Intent.ACTION_SEND }?.getStringExtra(Intent.EXTRA_TEXT)
        if (!text.isNullOrEmpty()) {
            SynoService.start(this)
            val app = applicationContext
            // O envio continua depois que esta tela fecha.
            CoroutineScope(Dispatchers.Main).launch {
                app.syno.start().join()
                Toast.makeText(app, app.syno.deliver(text).text, Toast.LENGTH_SHORT).show()
            }
        }
        finish()
    }
}
