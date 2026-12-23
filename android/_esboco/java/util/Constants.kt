package com.wdlctrl.syno.util

object Constants {
    // Capabilities
    val ALL_CAPABILITIES = listOf(
        "Pairing",
        "ClipboardText",
        "ClipboardImage",
        "ClipboardHistory",
        "FileTransfer",
        "FileManager",
        "SyncedFolders",
        "Notifications",
        "NotificationReply",
        "NotificationActions",
        "Calls",
        "CallHistory",
        "Messages",
        "MessagesSend",
        "MessagesMms",
        "ScreenMirroring",
        "ScreenRecording",
        "PhoneApps",
        "KeyboardInput",
        "TouchInput",
        "PhoneControls",
        "Touchpad",
        "AirMouse",
        "Keyboard",
        "VoiceTyping",
        "PresentationRemote",
        "Deck",
        "PcFileBrowser",
        "PcLock",
        "PcSleep",
        "PcWake",
        "Webcam",
        "PhotoScan",
        "PhoneSpeaker",
        "PhoneMic",
        "PcAudioToPhone",
        "MediaControls",
        "Battery",
        "FindDevice",
        "Timeline",
        "CommandPalette",
        "Shelf",
        "ConnectionDoctor",
    )

    val ELEVATED_CAPABILITIES = setOf(
        "PhoneApps",
        "TouchInput",
        "KeyboardInput",
        "ClipboardHistory",
        "ScreenRecording",
        "PhoneMic",
        "PcLock",
        "PcSleep",
    )

    val ADB_CAPABILITIES = setOf(
        "PhoneApps",
        "TouchInput",
        "KeyboardInput",
        "ScreenRecording",
    )

    // Preferences keys
    const val PREF_DEVICE_NAME = "device_name"
    const val PREF_AUTO_ACCEPT_PAIRING = "auto_accept_pairing"
    const val PREF_ALLOWED_CAPABILITIES = "allowed_capabilities"
    const val PREF_ENABLE_MDNS = "enable_mdns"
    const val PREF_ENABLE_RELAY = "enable_relay"
    const val PREF_RELAY_URL = "relay_url"

    // Notification channels
    const val CHANNEL_SYNO = "syno_general"
    const val CHANNEL_CALLS = "syno_calls"
    const val CHANNEL_MESSAGES = "syno_messages"
    const val CHANNEL_FILES = "syno_files"
    const val CHANNEL_SYSTEM = "syno_system"

    // Foreground service types
    const val FOREGROUND_TYPE_DATA_SYNC = "dataSync"
    const val FOREGROUND_TYPE_MEDIA_PROJECTION = "mediaProjection"
    const val FOREGROUND_TYPE_CAMERA = "camera"
    const val FOREGROUND_TYPE_MICROPHONE = "microphone"
    const val FOREGROUND_TYPE_MEDIA_PLAYBACK = "mediaPlayback"

    // Intents
    const val ACTION_PAIR = "com.wdlctrl.syno.PAIR"
    const val ACTION_SEND_CLIPBOARD = "com.wdlctrl.syno.SEND_CLIPBOARD"
    const val ACTION_SEND_FILE = "com.wdlctrl.syno.SEND_FILE"
    const val ACTION_OPEN_FILES = "com.wdlctrl.syno.OPEN_FILES"

    // Extras
    const val EXTRA_DEVICE_ID = "device_id"
    const val EXTRA_CAPABILITY = "capability"
    const val EXTRA_ENABLED = "enabled"
    const val EXTRA_CLIPBOARD_TEXT = "clipboard_text"
    const val EXTRA_FILE_URI = "file_uri"
    const val EXTRA_PAIRING_CODE = "pairing_code"

    // WorkManager tags
    const val WORK_SYNC_DEVICES = "sync_devices"
    const val WORK_CLEANUP_CLIPBOARD = "cleanup_clipboard"
    const val WORK_CLEANUP_NOTIFICATIONS = "cleanup_notifications"
    const val WORK_BACKUP_DATABASE = "backup_database"

    // Database
    const val DB_NAME = "syno.db"
    const val DB_VERSION = 1

    // File provider
    const val FILE_PROVIDER_AUTHORITY = "com.wdlctrl.syno.fileprovider"

    // Pairing
    const val PAIRING_CODE_LENGTH = 6
    const val PAIRING_TIMEOUT_MS = 60000

    // Connection
    const val CONNECTION_TIMEOUT_MS = 10000
    const val HEARTBEAT_INTERVAL_MS = 30000
    const val MAX_MESSAGE_SIZE = 16 * 1024 * 1024 // 16 MB

    // Clipboard
    const val MAX_CLIPBOARD_HISTORY = 100
    const val CLIPBOARD_CLEANUP_DAYS = 30

    // Notifications
    const val MAX_NOTIFICATIONS = 500
    const val NOTIFICATION_CLEANUP_DAYS = 7

    // File transfer
    const val CHUNK_SIZE = 64 * 1024 // 64 KB
    const val MAX_FILE_SIZE = 2L * 1024 * 1024 * 1024 // 2 GB
}