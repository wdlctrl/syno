# Syno ProGuard Rules

# Keep UniFFI generated classes
-keep class com.wdlctrl.syno.ffi.** { *; }
-keep interface com.wdlctrl.syno.ffi.** { *; }

# Keep Room entities
-keep class com.wdlctrl.syno.model.** { *; }

# Keep ViewModels
-keep class com.wdlctrl.syno.viewmodel.** { *; }

# Keep Services
-keep class com.wdlctrl.syno.service.** { *; }

# Keep Receivers
-keep class com.wdlctrl.syno.receiver.** { *; }

# Keep Compose components
-keep class com.wdlctrl.syno.ui.** { *; }

# Keep Kotlin coroutines
-keep class kotlinx.coroutines.** { *; }

# Keep Kotlinx serialization
-keep class kotlinx.serialization.** { *; }

# Keep OkHttp
-keep class okhttp3.** { *; }

# Keep Media3
-keep class androidx.media3.** { *; }

# Keep CameraX
-keep class androidx.camera.** { *; }

# Keep Coil
-keep class coil.** { *; }

# Keep ML Kit
-keep class com.google.mlkit.** { *; }

# Keep Protobuf (if used)
-keep class com.google.protobuf.** { *; }