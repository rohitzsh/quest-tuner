//! Isolated JNI access. The rest of the codebase never calls into the JVM
//! directly — it asks here. Demonstrates the Rust-only path to Android APIs via
//! the `jni` crate and `ndk_context`, with no Kotlin source.

use anyhow::{anyhow, Result};
use jni::objects::JObject;
use jni::JavaVM;
use tracing::warn;

/// Diagnostic identity pulled from the running Android context.
#[derive(Debug, Clone, Default)]
pub struct AppInfo {
    pub package_name: Option<String>,
    pub device_model: Option<String>,
}

/// Best-effort fetch of package + device model through JNI. Never panics; on
/// any failure the corresponding field is `None`.
pub fn app_info() -> AppInfo {
    match query() {
        Ok(info) => info,
        Err(e) => {
            warn!("JNI app_info failed: {e}");
            AppInfo::default()
        }
    }
}

fn query() -> Result<AppInfo> {
    // SAFETY: pointers come from the live `ndk_context`, valid for the app's
    // lifetime. We only attach to the current thread and make scoped calls.
    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }?;
    let mut env = vm.attach_current_thread()?;
    let activity = unsafe { JObject::from_raw(ctx.context().cast()) };

    let package_name = env
        .call_method(&activity, "getPackageName", "()Ljava/lang/String;", &[])
        .ok()
        .and_then(|v| v.l().ok())
        .and_then(|obj| {
            let jstr = jni::objects::JString::from(obj);
            env.get_string(&jstr).ok().map(|s| s.into())
        });

    // android.os.Build.MODEL is a static String field.
    let device_model = env
        .find_class("android/os/Build")
        .ok()
        .and_then(|class| env.get_static_field(class, "MODEL", "Ljava/lang/String;").ok())
        .and_then(|v| v.l().ok())
        .and_then(|obj| {
            let jstr = jni::objects::JString::from(obj);
            env.get_string(&jstr).ok().map(|s| s.into())
        });

    if package_name.is_none() && device_model.is_none() {
        return Err(anyhow!("no Android fields readable"));
    }
    Ok(AppInfo {
        package_name,
        device_model,
    })
}
