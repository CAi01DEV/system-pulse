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
            .temperature(TemperatureSensor::Gpu).ok();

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

pub fn snapshot() -> Value {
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
