package com.wdlctrl.syno

import android.app.Application
import android.content.Context

class SynoApplication : Application() {
    lateinit var repository: SynoRepository
        private set

    override fun onCreate() {
        super.onCreate()
        NativeContext.install(this)
        repository = SynoRepository(this)
    }
}

val Context.syno: SynoRepository
    get() = (applicationContext as SynoApplication).repository

/** Implementado em `core/syno-ffi/src/android.rs`. */
object NativeContext {
    init {
        System.loadLibrary("syno_ffi")
    }

    @JvmStatic
    external fun install(context: Context)
}
