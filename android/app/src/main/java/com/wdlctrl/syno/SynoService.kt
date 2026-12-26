package com.wdlctrl.syno

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.wifi.WifiManager
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** Mantém a conexão com o PC enquanto o app está em segundo plano. */
class SynoService : Service() {
    private val scope = CoroutineScope(Dispatchers.Main)
    private var lastFileNotification = 100
    private var multicast: WifiManager.MulticastLock? = null

    private val networkCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onLinkPropertiesChanged(network: Network, properties: LinkProperties) {
            syno.networkChanged()
        }

        override fun onLost(network: Network) {
            syno.networkChanged()
        }
    }

    /** O sistema avisa a cada variação de tensão; só interessa quando algo visível muda. */
    private val batteryReceiver = object : BroadcastReceiver() {
        private var last: Pair<Int?, Boolean>? = null

        override fun onReceive(context: Context, intent: Intent) {
            val now = intent.batteryPercent() to intent.isPlugged()
            if (now == last) return
            last = now
            syno.publishStatus()
        }
    }

    private val peripheralReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = syno.peripheralsChanged()
    }

    override fun onCreate() {
        super.onCreate()
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL, "Conexão com o PC", NotificationManager.IMPORTANCE_LOW)
        )
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(FILES_CHANNEL, "Arquivos recebidos", NotificationManager.IMPORTANCE_DEFAULT)
        )
        ServiceCompat.startForeground(
            this, NOTIFICATION_ID, notification("procurando dispositivos"),
            ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE,
        )

        // Sem isto o Wi-Fi descarta os pacotes de descoberta.
        multicast = getSystemService(WifiManager::class.java)
            .createMulticastLock("syno-mdns")
            .apply { setReferenceCounted(false); acquire() }
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(networkCallback)

        scope.launch { syno.received.collect(::notifyReceived) }
        syno.start()
        registerReceiver(batteryReceiver, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        // Exportado porque o Bluetooth avisa de outro processo; só o sistema pode mandar estes avisos.
        ContextCompat.registerReceiver(this, peripheralReceiver, PERIPHERAL_CHANGES, ContextCompat.RECEIVER_EXPORTED)
        scope.launch {
            syno.state.map { s -> s.devices.filter { it.connected }.map { it.name } }
                .distinctUntilChanged()
                .collect { connected ->
                    val text = if (connected.isEmpty()) "procurando dispositivos" else "conectado a ${connected.joinToString()}"
                    getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID, notification(text))
                }
        }
    }

    private fun notifyReceived(file: ReceivedFile) {
        val id = ++lastFileNotification
        val open = file.uri?.let {
            val view = Intent(Intent.ACTION_VIEW, it).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            PendingIntent.getActivity(this, id, view, PendingIntent.FLAG_IMMUTABLE)
        }
        val notification = NotificationCompat.Builder(this, FILES_CHANNEL)
            .setSmallIcon(R.drawable.ic_syno)
            .setContentTitle(file.name)
            .setContentText(if (open == null) "recebido, na pasta do syno; dê o acesso para ir a Downloads" else "recebido, em Downloads/syno")
            .setContentIntent(open)
            .setAutoCancel(true)
            .build()
        getSystemService(NotificationManager::class.java).notify(id, notification)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP_RINGING) {
            syno.stopRinging()
            return START_STICKY
        }
        if (intent?.action == ACTION_STOP) {
            preferences(this).edit().putBoolean(TURNED_OFF, true).apply()
            stopSelf()
            return START_NOT_STICKY
        }
        return START_STICKY
    }

    override fun onDestroy() {
        scope.cancel()
        unregisterReceiver(batteryReceiver)
        unregisterReceiver(peripheralReceiver)
        getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(networkCallback)
        multicast?.release()
        syno.stop()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun notification(text: String): Notification {
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val stop = PendingIntent.getService(
            this, 0, Intent(this, SynoService::class.java).setAction(ACTION_STOP), PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_syno)
            .setContentTitle("syno")
            .setContentText(text)
            .setContentIntent(open)
            .addAction(0, "desligar", stop)
            .setOngoing(true)
            .build()
    }

    companion object {
        private const val CHANNEL = "connection"
        private const val FILES_CHANNEL = "files"
        private const val NOTIFICATION_ID = 1
        private const val ACTION_STOP = "com.wdlctrl.syno.STOP"
        private const val ACTION_STOP_RINGING = "com.wdlctrl.syno.STOP_RINGING"
        private const val TURNED_OFF = "turned-off"

        private fun preferences(context: Context) = context.getSharedPreferences("service", Context.MODE_PRIVATE)

        /** O usuário usou "desligar"; vale até ele abrir o app. */
        fun wasTurnedOff(context: Context) = preferences(context).getBoolean(TURNED_OFF, false)

        fun stopRinging(context: Context): PendingIntent = PendingIntent.getService(
            context, 1, Intent(context, SynoService::class.java).setAction(ACTION_STOP_RINGING), PendingIntent.FLAG_IMMUTABLE,
        )

        fun start(context: Context) {
            preferences(context).edit().remove(TURNED_OFF).apply()
            ContextCompat.startForegroundService(context, Intent(context, SynoService::class.java))
        }
    }
}
