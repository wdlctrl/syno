package com.wdlctrl.syno

import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.RemoteInput
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.drawable.Drawable
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.graphics.drawable.toBitmap
import com.wdlctrl.syno.ffi.PhoneAction
import com.wdlctrl.syno.ffi.PhoneNotification
import java.io.ByteArrayOutputStream

private const val MAX_ITEMS = 60
private const val MAX_TEXT = 2000
private const val ICON_SIZE = 72

/** Uma notificação e o que decide se o PC deve chamar a atenção para ela. */
class Mirrored(val item: PhoneNotification, val audible: Boolean, val alertsOnce: Boolean)

/** O sistema liga este serviço enquanto o usuário mantiver o acesso às notificações. */
class NotificationListener : NotificationListenerService() {
    private val appIcons = HashMap<String, ByteArray?>()

    var media: MediaWatcher? = null
        private set

    override fun onListenerConnected() {
        current = this
        if (media == null) media = MediaWatcher(this) { syno.mediaChanged() }.also { it.start() }
        syno.notificationsChanged()
    }

    override fun onListenerDisconnected() {
        if (current === this) current = null
        stopMedia()
        syno.notificationsChanged()
        syno.mediaChanged()
    }

    private fun stopMedia() {
        media?.stop()
        media = null
    }

    override fun onDestroy() {
        if (current === this) current = null
        stopMedia()
        super.onDestroy()
    }

    override fun onNotificationPosted(sbn: StatusBarNotification) = syno.notificationsChanged()

    override fun onNotificationRemoved(sbn: StatusBarNotification) = syno.notificationsChanged()

    /** O que está na barra agora, das mais novas para as mais antigas, sem os apps silenciados. */
    @Synchronized
    fun read(choices: NotificationChoices): List<Mirrored> {
        val active = active()
        val groups = active.filterNot { it.isSummary() }.map { it.groupKey }.toSet()
        return active
            // As de players já aparecem nos controles de mídia.
            .filter { it.packageName != packageName && !it.isOngoing && !it.isPlayer() }
            // O resumo só repete o que os itens do grupo já dizem.
            .filterNot { it.isSummary() && it.groupKey in groups }
            .sortedByDescending { it.postTime }
            .mapNotNull { sbn ->
                val label = appLabel(sbn)
                choices.remember(sbn.packageName, label)
                if (choices.isMuted(sbn.packageName)) null else mirror(sbn, label)
            }
            .take(MAX_ITEMS)
    }

    fun dismiss(id: String) {
        if (find(id)?.isClearable == true) cancelNotification(id)
    }

    /** Devolve `false` se a notificação ou a ação não existe mais. */
    fun act(id: String, actionId: String, reply: String?): Boolean {
        val action = find(id)?.notification?.usableActions()?.find { it.first == actionId }?.second ?: return false
        val input = action.textInput()
        if ((input == null) != (reply == null)) return false
        return try {
            if (input == null) {
                action.actionIntent.send()
            } else {
                val answer = Intent().addFlags(Intent.FLAG_RECEIVER_FOREGROUND)
                RemoteInput.addResultsToIntent(action.remoteInputs, answer, Bundle().apply { putCharSequence(input.resultKey, reply) })
                action.actionIntent.send(this, 0, answer)
            }
            true
        } catch (e: PendingIntent.CanceledException) {
            Log.w("syno", "ação de notificação cancelada pelo app", e)
            false
        }
    }

    /** O sistema recusa a leitura se o acesso acabou de ser retirado. */
    private fun active(): List<StatusBarNotification> = try {
        activeNotifications?.toList().orEmpty()
    } catch (e: SecurityException) {
        emptyList()
    }

    private fun find(id: String) = active().find { it.key == id && it.packageName != packageName }

    private fun mirror(sbn: StatusBarNotification, label: String): Mirrored? {
        val notification = sbn.notification
        val extras = notification.extras
        val title = (extras.getCharSequence(Notification.EXTRA_CONVERSATION_TITLE) ?: extras.getCharSequence(Notification.EXTRA_TITLE))
            ?.toString()?.trim().orEmpty()
        val text = notification.fullText().trim().take(MAX_TEXT)
        if (title.isEmpty() && text.isEmpty()) return null

        val ranking = Ranking()
        val ranked = currentRanking?.getRanking(sbn.key, ranking) == true
        return Mirrored(
            PhoneNotification(
                id = sbn.key,
                `package` = sbn.packageName,
                app = label,
                title = title,
                text = text,
                icon = notification.getLargeIcon()?.let { png(it.loadDrawable(this)) } ?: appIcon(sbn.packageName),
                actions = notification.usableActions().map { (id, action) -> PhoneAction(id, action.title.toString(), action.textInput() != null) },
                timestampMs = sbn.postTime,
                dismissible = sbn.isClearable,
                alert = false,
            ),
            // Respeita o que está em silêncio e o "não perturbe" do telefone.
            audible = ranked && ranking.importance >= NotificationManager.IMPORTANCE_DEFAULT && ranking.matchesInterruptionFilter(),
            alertsOnce = notification.flags and Notification.FLAG_ONLY_ALERT_ONCE != 0,
        )
    }

    private fun Notification.fullText(): String {
        NotificationCompat.MessagingStyle.extractMessagingStyleFromNotification(this)?.let { chat ->
            val messages = chat.messages.takeLast(5)
            if (messages.isNotEmpty()) return messages.joinToString("\n") { message ->
                val sender = message.person?.name
                val said = message.text ?: ""
                when {
                    sender == null -> "você: $said"
                    chat.isGroupConversation -> "$sender: $said"
                    else -> said.toString()
                }
            }
        }
        extras.getCharSequenceArray(Notification.EXTRA_TEXT_LINES)?.takeIf { it.isNotEmpty() }?.let { return it.joinToString("\n") }
        return (extras.getCharSequence(Notification.EXTRA_BIG_TEXT) ?: extras.getCharSequence(Notification.EXTRA_TEXT))?.toString().orEmpty()
    }

    /** O nome entra na identidade: se o app trocar as ações, a antiga não dispara outra coisa. */
    private fun Notification.usableActions(): List<Pair<String, Notification.Action>> = actions.orEmpty().withIndex()
        .filter { (_, action) -> !action.title.isNullOrBlank() && action.actionIntent != null }
        // O telefone só faria estas depois de desbloqueado.
        .filterNot { (_, action) -> Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && action.isAuthenticationRequired }
        .map { (index, action) -> "$index|${action.title}" to action }

    private fun Notification.Action.textInput(): RemoteInput? = remoteInputs?.find { it.allowFreeFormInput }

    private fun StatusBarNotification.isSummary() = notification.flags and Notification.FLAG_GROUP_SUMMARY != 0

    private fun StatusBarNotification.isPlayer() = notification.extras.containsKey(Notification.EXTRA_MEDIA_SESSION)

    private fun appLabel(sbn: StatusBarNotification): String = try {
        packageManager.getApplicationLabel(appInfo(sbn.packageName)).toString()
    } catch (e: PackageManager.NameNotFoundException) {
        sbn.packageName
    }

    private fun appInfo(name: String): ApplicationInfo = packageManager.getApplicationInfo(name, 0)

    private fun appIcon(name: String): ByteArray? = appIcons.getOrPut(name) {
        try {
            png(packageManager.getApplicationIcon(name))
        } catch (e: PackageManager.NameNotFoundException) {
            null
        }
    }

    private fun png(drawable: Drawable?): ByteArray? = drawable?.toBitmap(ICON_SIZE, ICON_SIZE, Bitmap.Config.ARGB_8888)?.let {
        ByteArrayOutputStream().apply { it.compress(Bitmap.CompressFormat.PNG, 100, this) }.toByteArray()
    }

    companion object {
        /** Nulo quando falta o acesso ou o sistema ainda não ligou o serviço. */
        @Volatile
        var current: NotificationListener? = null
            private set

        fun isGranted(context: Context): Boolean =
            context.packageName in NotificationManagerCompat.getEnabledListenerPackages(context)

        /** Tela do Android onde o acesso é dado. */
        fun settings(context: Context): Intent = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS).putExtra(
                Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME,
                ComponentName(context, NotificationListener::class.java).flattenToString(),
            )
        } else {
            Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)
        }
    }
}

data class NotificationApp(val id: String, val label: String, val muted: Boolean)

/** Apps que já mandaram notificações e quais o usuário não quer ver no PC. */
class NotificationChoices(context: Context) {
    private val names = context.getSharedPreferences("notification-apps", Context.MODE_PRIVATE)
    private val muted = context.getSharedPreferences("notification-muted", Context.MODE_PRIVATE)

    fun remember(id: String, label: String) {
        if (names.getString(id, null) != label) names.edit().putString(id, label).apply()
    }

    fun isMuted(id: String) = muted.contains(id)

    fun setMuted(id: String, value: Boolean) =
        muted.edit().apply { if (value) putBoolean(id, true) else remove(id) }.apply()

    fun all(): List<NotificationApp> = names.all
        .map { (id, label) -> NotificationApp(id, label.toString(), isMuted(id)) }
        .sortedBy { it.label.lowercase() }
}

/** `equals` de `ByteArray` compara a referência, não o conteúdo. */
fun PhoneNotification.sameAs(other: PhoneNotification) =
    copy(icon = null) == other.copy(icon = null) && icon.contentEquals(other.icon)
