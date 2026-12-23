package com.wdlctrl.syno.model

import androidx.room.Entity
import androidx.room.PrimaryKey
import kotlinx.serialization.Serializable

@Entity(tableName = "devices")
@Serializable
data class Device(
    @PrimaryKey val id: String,
    val name: String,
    val platform: String,
    val osVersion: String,
    val appVersion: String,
    val publicKey: ByteArray = ByteArray(0),
    val addedAt: Long = System.currentTimeMillis(),
    val lastSeen: Long = System.currentTimeMillis(),
    val isTrusted: Boolean = true,
    val isConnected: Boolean = false,
) {
    fun toModel(): DeviceModel = DeviceModel(
        id = id,
        name = name,
        platform = platform,
        osVersion = osVersion,
        appVersion = appVersion,
        isConnected = isConnected
    )
}

@Serializable
data class DeviceModel(
    val id: String,
    val name: String,
    val platform: String,
    val osVersion: String,
    val appVersion: String,
    val isConnected: Boolean = false,
)

@Entity(tableName = "capabilities")
@Serializable
data class Capability(
    @PrimaryKey val deviceId: String,
    val capability: String,
    val enabled: Boolean = false,
    val available: Boolean = true,
    val allowed: Boolean = true,
    val mutual: Boolean = true,
    val requiresElevated: Boolean = false,
    val requiresAdb: Boolean = false,
) {
    fun toState(): CapabilityState = CapabilityState(
        enabled = enabled,
        available = available,
        allowed = allowed,
        mutual = mutual,
        requiresElevated = requiresElevated,
        requiresAdb = requiresAdb,
    )
}

@Serializable
data class CapabilityState(
    val enabled: Boolean,
    val available: Boolean,
    val allowed: Boolean,
    val mutual: Boolean,
    val requiresElevated: Boolean,
    val requiresAdb: Boolean,
)

@Entity(tableName = "clipboard_history")
@Serializable
data class ClipboardItem(
    @PrimaryKey val id: String,
    val contentType: Int, // 0 = text, 1 = image
    val text: String? = null,
    val imageData: ByteArray? = null,
    val imageMime: String? = null,
    val timestamp: Long = System.currentTimeMillis(),
    val sourceDeviceId: String,
    val isPassword: Boolean = false,
)

@Entity(tableName = "notifications")
@Serializable
data class Notification(
    @PrimaryKey val id: String,
    val packageName: String,
    val title: String,
    val text: String,
    val subtext: String? = null,
    val largeIcon: ByteArray? = null,
    val smallIcon: ByteArray? = null,
    val actions: String = "[]", // JSON array
    val category: String,
    val timestamp: Long = System.currentTimeMillis(),
    val ongoing: Boolean = false,
    val color: Int = 0,
    val people: String = "[]", // JSON array
    val shortcutId: String? = null,
    val groupKey: String? = null,
)

@Entity(tableName = "messages")
@Serializable
data class Message(
    @PrimaryKey val id: String,
    val conversationId: String,
    val content: String,
    val sender: String,
    val timestamp: Long = System.currentTimeMillis(),
    val attachmentType: Int = -1, // -1 = none, 0 = image, 1 = video, 2 = audio, 3 = document
    val attachmentData: ByteArray? = null,
    val attachmentMime: String? = null,
    val isRead: Boolean = false,
    val isSent: Boolean = true,
)

@Entity(tableName = "conversations")
@Serializable
data class Conversation(
    @PrimaryKey val id: String,
    val name: String,
    val participants: String = "[]", // JSON array
    val lastMessage: String? = null,
    val lastMessageTime: Long = 0,
    val unreadCount: Int = 0,
    val avatar: ByteArray? = null,
    val isGroup: Boolean = false,
    val platform: Int = 0, // 0 = SMS, 1 = MMS, 2 = RCS, 3 = WhatsApp, etc.
)