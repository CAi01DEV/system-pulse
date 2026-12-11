use std::fs;
use std::path::Path;
use serde_json::{json, Value};

fn read(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok()
        .map(|s| s.trim().to_string())
}

fn number(path: impl AsRef<Path>) -> Option<f64> {
    read(path)?.parse::<f64>().ok()
        .filter(|v| v.is_finite())
}

fn temperature(driver: &str) -> Option<f64> {
    for entry in fs::read_dir("/sys/class/hwmon").ok()?.flatten() {
        let p = entry.path();

        if read(p.join("name")).as_deref() == Some(driver) {
            if let Some(t) = number(p.join("temp1_input")) {
                return Some(t / 1000.0);
            }
        }
    }
    None
}

fn gpu_clock(path: &Path) -> Option<f64> {
    let data = read(path)?;

    let line = data.lines()
        .find(|l| l.contains('*'))?;

    let value = line.split_once(':')?.1
        .split_whitespace().next()?;

    value.trim_end_matches("Mhz")
        .trim_end_matches("MHz")
        .parse().ok()
}

fn gpu() -> Value {
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();

            let Some(index) = name.strip_prefix("card") else {
                continue;
            };

            if index.parse::<u32>().is_err() {
                continue;
            }

            let p = entry.path().join("device");

            if !p.join("gpu_busy_percent").exists() {
                continue;
            }

            let vendor = read(p.join("vendor"));

            let name = match vendor.as_deref() {
                Some("0x1002") => "AMD Radeon Graphics",
                Some("0x8086") => "Intel Graphics",
                Some("0x10de") => "NVIDIA Graphics",
                _ => "Graphics Adapter"
            };

            return json!({
                "name": name,
                "usage": number(p.join("gpu_busy_percent")),
                "vram_total": number(p.join("mem_info_vram_total")),
                "vram_used": number(p.join("mem_info_vram_used")),
                "shared_total": number(p.join("mem_info_gtt_total")),
                "shared_used": number(p.join("mem_info_gtt_used")),
                "clock_mhz": gpu_clock(&p.join("pp_dpm_sclk")),
                "memory_clock_mhz": gpu_clock(&p.join("pp_dpm_mclk"))
            });
        }
    }

    json!({})
}

fn battery() -> Value {
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            let p = entry.path();

            if read(p.join("type")).as_deref() != Some("Battery") {
                continue;
            }

            let power = number(p.join("power_now"))
                .map(|n| n.abs() / 1_000_000.0)
                .or_else(|| {
                    Some(
                        (number(p.join("current_now"))?
                        * number(p.join("voltage_now"))?).abs()
                        / 1_000_000_000_000.0
                    )
                });

            return json!({
                "level": number(p.join("capacity")),
                "status": read(p.join("status")),
                "power_w": power,
                "voltage_v": number(p.join("voltage_now"))
                    .map(|v| v / 1_000_000.0)
            });
        }
    }

    json!({})
}

fn fans() -> Vec<Value> {
    let mut result = Vec::new();

    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let p = entry.path();

            let name = read(p.join("name"))
                .unwrap_or_default();

            for i in 1..=4 {
                if let Some(rpm) = number(
                    p.join(format!("fan{}_input", i))
                ) {
                    result.push(json!({
                        "name": format!("{} Fan {}", name, i),
                        "rpm": rpm
                    }));
                }
            }
        }
    }

    result
}

pub fn snapshot() -> Value {
    json!({
        "cpu_temperature": temperature("k10temp")
            .or_else(|| temperature("coretemp")),
        "gpu_temperature": temperature("amdgpu"),
        "disk_temperature": temperature("nvme"),
        "gpu": gpu(),
        "battery": battery(),
        "fans": fans()
    })
}
