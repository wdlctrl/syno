package com.wdlctrl.syno.service

import android.app.Service
import android.content.Intent
import android.os.IBinder
import androidx.lifecycle.LifecycleService

class ClipboardMonitorService : LifecycleService() {
    override fun onCreate() {
        super.onCreate()
        // Monitor clipboard changes
    }

    override fun onBind(intent: Intent?): IBinder? = null
}

class FileTransferService : LifecycleService() {
    override fun onCreate() {
        super.onCreate()
    }

    override fun onBind(intent: Intent?): IBinder? = null
}

class ScreenMirrorService : LifecycleService() {
    override fun onCreate() {
        super.onCreate()
    }

    override fun onBind(intent: Intent?): IBinder? = null
}

class WebcamService : LifecycleService() {
    override fun onCreate() {
        super.onCreate()
    }

    override fun onBind(intent: Intent?): IBinder? = null
}

class AudioService : LifecycleService() {
    override fun onCreate() {
        super.onCreate()
    }

    override fun onBind(intent: Intent?): IBinder? = null
}