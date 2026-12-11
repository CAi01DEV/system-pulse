use serde_json::Value;

pub struct Alerts {
    app: tauri::AppHandle,
    active: [bool; 6],
    streak: [u8; 6],
}

impl Alerts {
    pub fn new(app: tauri::AppHandle) -> Self {
        Self {
            app,
            active: [false; 6],
            streak: [0; 6],
        }
    }

    pub fn check(&mut self, data: &Value) -> Vec<String> {
        let number = |path: &str| {
            data.pointer(path).and_then(Value::as_f64)
        };

        let ram = match (
            number("/memory/used"),
            number("/memory/total")
        ) {
            (Some(u), Some(t)) if t > 0.0 => Some(u / t * 100.0),
            _ => None,
        };

        let disk = data["disks"].as_array()
            .and_then(|disks| {
                disks.iter().find(|d| d["is_system"].as_bool() == Some(true))
            })
            .and_then(|d| {
                let total = d["total"].as_f64()?;
                let used = d["used"].as_f64()?;
                if total > 0.0 {
                    Some(used / total * 100.0)
                } else {
                    None
                }
            });

        let battery = if data["native"]["battery"]["status"]
            .as_str() == Some("Discharging")
        {
            number("/native/battery/level")
        } else {
            Some(100.0)
        };

        let rules = [
            ("CPU temperature", number("/native/cpu_temperature"), 90.0, 5.0, false, "°C"),
            ("GPU temperature", number("/native/gpu_temperature"), 90.0, 5.0, false, "°C"),
            ("NVMe temperature", number("/native/disk_temperature"), 75.0, 5.0, false, "°C"),
            ("Memory usage", ram, 95.0, 5.0, false, "%"),
            ("Disk usage", disk, 97.0, 2.0, false, "%"),
            ("Low battery", battery, 10.0, 5.0, true, "%"),
        ];

        let mut current = Vec::new();
        let mut newly_triggered = Vec::new();

        for (i, (name, value, limit, margin, low, unit))
            in rules.iter().copied().enumerate()
        {
            let Some(v) = value else {
                self.streak[i] = 0;
                continue;
            };

            let exceeded = if low {
                v <= limit
            } else {
                v >= limit
            };

            let recovered = if low {
                v >= limit + margin
            } else {
                v <= limit - margin
            };

            if recovered {
                self.active[i] = false;
            }

            if exceeded {
                self.streak[i] = self.streak[i].saturating_add(1);

                if self.streak[i] >= 3 && !self.active[i] {
                    self.active[i] = true;

                    newly_triggered.push(
                        format!("{}: {:.1}{}", name, v, unit)
                    );
                }
            } else {
                self.streak[i] = 0;
            }

            if self.active[i] {
                current.push(
                    format!("{}: {:.1}{}", name, v, unit)
                );
            }
        }


        if !newly_triggered.is_empty() {
            use tauri_plugin_notification::NotificationExt;

            if let Err(e) = self.app.notification()
                .builder()
                .title("SYSTEM PULSE — Warning")
                .body(newly_triggered.join("\\n"))
                .show()
            {
                eprintln!("Notification unavailable: {}", e);
            }
        }

        current
    }
}
