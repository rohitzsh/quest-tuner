//! Android/Quest platform glue. This is the *only* crate allowed to touch JNI
//! and Android-native property APIs; everything else depends on the
//! [`CommandExecutor`] trait.
//!
//! On non-Android hosts a stub [`AndroidExecutor`] is compiled so the workspace
//! still builds and tests off-device.

#[cfg(target_os = "android")]
mod android_impl;
#[cfg(target_os = "android")]
mod jni_info;

#[cfg(target_os = "android")]
pub use android_impl::AndroidExecutor;
#[cfg(target_os = "android")]
pub use jni_info::{app_info, AppInfo};

#[cfg(not(target_os = "android"))]
mod host_stub;
#[cfg(not(target_os = "android"))]
pub use host_stub::{app_info, AndroidExecutor, AppInfo};
