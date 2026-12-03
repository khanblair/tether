use jni::EnvUnowned;
use jni::errors::LogErrorAndDefault;
use jni::jni_mangle;
use jni::objects::{JClass, JObject};

/// Initializes the Android verifier used by git HTTPS transport.
///
/// `TlsInit.nativeInit` is a static method because the Kotlin declaration uses `@JvmStatic`.
/// JNI therefore passes the declaring class as `JClass`, and `jni_mangle` exports
/// `Java_app_tether_core_TlsInit_nativeInit` from this function.
#[jni_mangle("app.tether.core.TlsInit")]
#[expect(
    unreachable_pub,
    reason = "jni_mangle requires pub and exports this function by its JNI symbol"
)]
pub fn native_init<'caller>(
    mut unowned_env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    context: JObject<'caller>,
) -> bool {
    unowned_env
        .with_env(|env| -> jni::errors::Result<bool> {
            rustls_platform_verifier::android::init_with_env(env, context)?;
            Ok(true)
        })
        .resolve::<LogErrorAndDefault>()
}
