use jni::objects::{JClass, JObject};
use jni::JNIEnv;
use std::sync::Once;

/// Entrega o contexto do app às bibliotecas de rede, que o usam para listar as
/// interfaces. Precisa rodar antes de abrir o `SynoNode`.
#[no_mangle]
pub extern "system" fn Java_com_wdlctrl_syno_NativeContext_install(env: JNIEnv, _class: JClass, context: JObject) {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let (Ok(vm), Ok(context)) = (env.get_java_vm(), env.new_global_ref(context)) else {
            return;
        };
        // SAFETY: a JavaVM vive até o fim do processo, e a referência global é
        // vazada logo abaixo para viver o mesmo tanto.
        unsafe {
            ndk_context::initialize_android_context(vm.get_java_vm_pointer().cast(), context.as_obj().as_raw().cast());
        }
        std::mem::forget(context);
    });
}
