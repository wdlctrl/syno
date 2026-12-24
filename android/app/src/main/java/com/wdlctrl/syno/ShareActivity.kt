package com.wdlctrl.syno

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.widget.Toast
import androidx.core.content.IntentCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/** Recebe texto ou arquivos do menu Compartilhar e envia ao dispositivo selecionado. */
class ShareActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val uris = sharedFiles()
        val text = intent.getStringExtra(Intent.EXTRA_TEXT)
        if (uris.isEmpty() && text.isNullOrEmpty()) return finish()

        val shelving = intent.component?.className?.endsWith(".LeaveOnShelf") == true
        val copying = intent.component?.className?.endsWith(".CopyToPc") == true && uris.size == 1

        SynoService.start(this)
        val app = applicationContext
        // O envio continua depois que esta tela fecha.
        CoroutineScope(Dispatchers.Main).launch {
            // A permissão de leitura acaba junto com esta tela: abrir tudo antes de fechar.
            val image = if (copying) app.syno.openImage(uris[0]) else null
            val files = if (uris.isEmpty() || copying) emptyList() else app.syno.open(uris)
            finish()
            app.syno.start().join()
            val notice = when {
                shelving && uris.isEmpty() -> app.syno.shelve(text.orEmpty())
                shelving -> app.syno.shelve(files, uris.size)
                copying -> app.syno.deliverImage(image)
                uris.isEmpty() -> app.syno.deliver(text.orEmpty())
                else -> app.syno.deliverFiles(files, uris.size - files.size)
            }
            Toast.makeText(app, notice.text, Toast.LENGTH_SHORT).show()
        }
    }

    private fun sharedFiles(): List<Uri> = when (intent.action) {
        Intent.ACTION_SEND -> listOfNotNull(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))
        Intent.ACTION_SEND_MULTIPLE -> IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
        else -> emptyList()
    }
}
