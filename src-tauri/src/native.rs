use serde_json::Value;

#[cfg(target_os = "linux")]
#[path = "native_linux.rs"]
mod linux;

#[cfg(target_os = "windows")]
#[path = "native_windows.rs"]
mod windows;

pub fn snapshot() -> Value {
    #[cfg(target_os = "linux")]
    { linux::snapshot() }

    #[cfg(target_os = "windows")]
    { windows::snapshot() }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    { serde_json::json!({}) }
}

#[cfg(target_os = "windows")]
pub use windows::start_sensor_helper;
