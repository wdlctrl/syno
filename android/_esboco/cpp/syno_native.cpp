#include <jni.h>
#include <syno_ffi.h>

extern "C" {

JNIEXPORT jlong JNICALL
Java_com_wdlctrl_syno_util_NativeLib_createCore(JNIEnv* env, jobject thiz) {
    // Create SynoCore instance
    SynoCore* core = syno_core_new_with_defaults();
    return reinterpret_cast<jlong>(core);
}

JNIEXPORT void JNICALL
Java_com_wdlctrl_syno_util_NativeLib_destroyCore(JNIEnv* env, jobject thiz, jlong handle) {
    SynoCore* core = reinterpret_cast<SynoCore*>(handle);
    syno_core_free(core);
}

JNIEXPORT void JNICALL
Java_com_wdlctrl_syno_util_NativeLib_start(JNIEnv* env, jobject thiz, jlong handle) {
    SynoCore* core = reinterpret_cast<SynoCore*>(handle);
    syno_core_start(core);
}

JNIEXPORT void JNICALL
Java_com_wdlctrl_syno_util_NativeLib_stop(JNIEnv* env, jobject thiz, jlong handle) {
    SynoCore* core = reinterpret_cast<SynoCore*>(handle);
    syno_core_stop(core);
}

JNIEXPORT jbyteArray JNICALL
Java_com_wdlctrl_syno_util_NativeLib_pairByQr(JNIEnv* env, jobject thiz, jlong handle, jbyteArray qrData) {
    SynoCore* core = reinterpret_cast<SynoCore*>(handle);
    jbyte* data = env->GetByteArrayElements(qrData, nullptr);
    jsize len = env->GetArrayLength(qrData);
    
    SynoDeviceInfo* device = syno_core_pair_by_qr(core, data, len);
    env->ReleaseByteArrayElements(qrData, data, JNI_ABORT);
    
    if (!device) return nullptr;
    
    // Serialize device info to bytes
    // This would use the UniFFI generated serialization
    return nullptr; // Placeholder
}

JNIEXPORT jbyteArray JNICALL
Java_com_wdlctrl_syno_util_NativeLib_pairByCode(JNIEnv* env, jobject thiz, jlong handle, jstring code) {
    SynoCore* core = reinterpret_cast<SynoCore*>(handle);
    const char* codeStr = env->GetStringUTFChars(code, nullptr);
    
    SynoDeviceInfo* device = syno_core_pair_by_code(core, codeStr);
    env->ReleaseStringUTFChars(code, codeStr);
    
    if (!device) return nullptr;
    return nullptr; // Placeholder
}

JNIEXPORT jobjectArray JNICALL
Java_com_wdlctrl_syno_util_NativeLib_getPairedDevices(JNIEnv* env, jobject thiz, jlong handle) {
    SynoCore* core = reinterpret_cast<SynoCore*>(handle);
    SynoDeviceInfoList* list = syno_core_get_paired_devices(core);
    // Convert to Java array
    return nullptr; // Placeholder
}

JNIEXPORT void JNICALL
Java_com_wdlctrl_syno_util_NativeLib_removeDevice(JNIEnv* env, jobject thiz, jlong handle, jstring deviceId) {
    SynoCore* core = reinterpret_cast<SynoCore*>(handle);
    const char* idStr = env->GetStringUTFChars(deviceId, nullptr);
    // Parse UUID and call remove
    env->ReleaseStringUTFChars(deviceId, idStr);
}

JNIEXPORT void JNICALL
Java_com_wdlctrl_syno_util_NativeLib_toggleFeature(JNIEnv* env, jobject thiz, jlong handle, jstring deviceId, jint capability, jboolean enabled) {
    SynoCore* core = reinterpret_cast<SynoCore*>(handle);
    const char* idStr = env->GetStringUTFChars(deviceId, nullptr);
    // Parse UUID and call toggle
    env->ReleaseStringUTFChars(deviceId, idStr);
}

JNIEXPORT void JNICALL
Java_com_wdlctrl_syno_util_NativeLib_sendClipboardText(JNIEnv* env, jobject thiz, jlong handle, jstring deviceId, jstring text) {
    SynoCore* core = reinterpret_cast<SynoCore*>(handle);
    const char* idStr = env->GetStringUTFChars(deviceId, nullptr);
    const char* textStr = env->GetStringUTFChars(text, nullptr);
    // Send clipboard
    env->ReleaseStringUTFChars(deviceId, idStr);
    env->ReleaseStringUTFChars(text, textStr);
}

} // extern "C"