use serde_json::{json, Value};
use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{
    Clock, TemperatureSensor
};

#[repr(C)]
struct PowerStatus {
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
    system_status_flag: u8,
    battery_life_time: u32,
    battery_full_life_time: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemPowerStatus(
        status: *mut PowerStatus
    ) -> i32;
}

fn battery() -> Value {
    let mut status = PowerStatus {
        ac_line_status: 255,
        battery_flag: 255,
        battery_life_percent: 255,
        system_status_flag: 0,
        battery_life_time: u32::MAX,
        battery_full_life_time: u32::MAX,
    };

    let result = unsafe {
        GetSystemPowerStatus(&mut status)
    };

    if result == 0 {
        return json!({});
    }

    if status.battery_flag != 255
        && status.battery_flag & 128 != 0
    {
        return json!({
            "status": "No battery"
        });
    }

    let level = if status.battery_life_percent <= 100 {
        Some(status.battery_life_percent)
    } else {
        None
    };

    let state = if status.battery_flag != 255
        && status.battery_flag & 8 != 0
    {
        "Charging"
    } else if status.ac_line_status == 1 {
        if level == Some(100) {
            "Full"
        } else {
            "Plugged in"
        }
    } else if status.ac_line_status == 0 {
        "Discharging"
    } else {
        "N/A"
    };

    json!({
        "level": level,
        "status": state,
        "power_w": null,
        "voltage_v": null
    })
}

fn load_nvml() -> Option<Nvml> {
    let mut paths = Vec::new();

    if let Some(root) = std::env::var_os("SystemRoot") {
        paths.push(
            std::path::PathBuf::from(root)
                .join("System32")
                .join("nvml.dll")
        );
    }

    if let Some(root) = std::env::var_os("ProgramFiles") {
        paths.push(
            std::path::PathBuf::from(root)
                .join("NVIDIA Corporation")
                .join("NVSMI")
                .join("nvml.dll")
        );
    }

    for path in paths {
        if let Ok(nvml) = Nvml::builder()
            .lib_path(path.as_os_str())
            .init()
        {
            return Some(nvml);
        }
    }

    None
}

thread_local! {
    static NVIDIA: Option<Nvml> = load_nvml();
}

fn gpu() -> (Value, Option<u32>) {
    NVIDIA.with(|nvml| {
        let Some(nvml) = nvml.as_ref() else {
            return (json!({}), None);
        };

        let Ok(device) = nvml.device_by_index(0) else {
            return (json!({}), None);
        };

        let memory = device.memory_info().ok();

        let temperature = device
            .temperature(TemperatureSensor::Gpu).ok()
                .filter(|t| *t > 0 && *t <= 150);

        let data = json!({
            "name": device.name().ok(),
            "usage": device.utilization_rates()
                .ok().map(|u| u.gpu),
            "clock_mhz": device
                .clock_info(Clock::Graphics).ok(),
            "memory_clock_mhz": device
                .clock_info(Clock::Memory).ok(),
            "vram_used": memory.as_ref().map(|m| m.used),
            "vram_total": memory.as_ref().map(|m| m.total),
            "power_w": device.power_usage().ok()
                .map(|w| w as f64 / 1000.0)
        });

        (data, temperature)
    })
}

fn base_snapshot() -> Value {
    let (graphics, gpu_temperature) = gpu();

    json!({
        "cpu_temperature": null,
        "gpu_temperature": gpu_temperature,
        "disk_temperature": null,
        "gpu": graphics,
        "battery": battery(),
        "fans": []
    })
}


use std::io::{BufRead, BufReader};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use std::os::windows::process::CommandExt;

static SENSOR_DATA:
    OnceLock<Mutex<Option<(Instant, Value)>>> =
    OnceLock::new();

pub fn start_sensor_helper(path: std::path::PathBuf) {
    std::thread::spawn(move || {
        use std::process::{Command, Stdio};

        let cache = SENSOR_DATA.get_or_init(
            || Mutex::new(None)
        );

        let mut child = match Command::new(path)
            .arg(std::process::id().to_string())
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
        {
            Ok(child) => child,
            Err(e) => {
                eprintln!("Sensor helper unavailable: {}", e);
                return;
            }
        };

        if let Some(stdout) = child.stdout.take() {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break; };

                if let Ok(value) =
                    serde_json::from_str::<Value>(&line)
                {
                    if let Ok(mut state) = cache.lock() {
                        *state = Some((Instant::now(), value));
                    }
                }
            }
        }

        let _ = child.wait();

        if let Ok(mut state) = cache.lock() {
            *state = None;
        }
    });
}

pub fn snapshot() -> Value {
    let mut result = base_snapshot();

    result["sensor_status"] =
        json!("Sensor engine unavailable or initializing");
    result["temperatures"] = json!([]);

    let latest = SENSOR_DATA
        .get()
        .and_then(|cache| {
            let state = cache.lock().ok()?;

            state.as_ref()
                .filter(|(time, _)|
                    time.elapsed() < Duration::from_secs(8))
                .map(|(_, data)| data.clone())
        });

    if let Some(data) = latest {
        for key in [
            "fans",
            "temperatures",
            "sensor_status",
            "pawnio_installed",
            "administrator",
            "detected_devices",
            "sensor_diagnostics"
        ] {
            if let Some(value) = data.get(key) {
                result[key] = value.clone();
            }
        }

        for key in ["cpu_temperature", "disk_temperature"] {
            if let Some(value) =
                data.get(key).filter(|v| !v.is_null())
            {
                result[key] = value.clone();
            }
        }

        let has_gpu_data =
            data["gpu_temperature"].is_number() ||
            data["gpu"]["usage"].is_number() ||
            data["gpu"]["clock_mhz"].is_number();

        if has_gpu_data {
            let normalize = |value: &Value| {
                value.as_str().unwrap_or("")
                    .to_lowercase()
                    .replace("(tm)", "")
                    .replace("(r)", "")
                    .chars()
                    .filter(|c| c.is_alphanumeric())
                    .collect::<String>()
            };

            let current_name = normalize(
                &result["gpu"]["name"]);

            let helper_name = normalize(
                &data["gpu"]["name"]);

            let same_gpu = !current_name.is_empty()
                && current_name == helper_name;

            if data["gpu_temperature"].is_number()
                || !same_gpu
            {
                result["gpu_temperature"] =
                    data["gpu_temperature"].clone();
            }

            if same_gpu {
                if let Some(fields) = data["gpu"].as_object() {
                    for (key, value) in fields {
                        if !value.is_null() {
                            result["gpu"][key.as_str()] =
                                value.clone();
                        }
                    }
                }
            } else {
                result["gpu"] = data["gpu"].clone();
            }
        }
    }

    result
}
