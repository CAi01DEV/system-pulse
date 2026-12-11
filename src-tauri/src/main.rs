#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod native;
mod alerts;

use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::Instant;
use sysinfo::{System, Disks, Networks, Components};


fn is_system_disk(path: &std::path::Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        let drive = std::env::var("SystemDrive")
            .unwrap_or_else(|_| "C:".to_string());

        path.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .eq_ignore_ascii_case(
                drive.trim_end_matches(['\\', '/'])
            )
    }

    #[cfg(not(target_os = "windows"))]
    {
        path == std::path::Path::new("/")
    }
}

struct Monitor {
    system: System,
    disks: Disks,
    networks: Networks,
    components: Components,
    last_sample: Instant,
}

impl Monitor {
    fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_all();
        system.refresh_memory();

        Self {
            system,
            disks: Disks::new_with_refreshed_list(),
            networks: Networks::new_with_refreshed_list(),
            components: Components::new_with_refreshed_list(),
            last_sample: Instant::now(),
        }
    }

    fn snapshot(&mut self) -> Value {
        let elapsed = self.last_sample.elapsed().as_secs_f64().max(0.001);
        self.last_sample = Instant::now();

        self.system.refresh_cpu_all();
        self.system.refresh_memory();
        self.disks.refresh(true);
        self.networks.refresh(true);
        self.components.refresh(true);

        let cpus: Vec<Value> = self.system.cpus()
            .iter()
            .map(|cpu| {
                json!({
                    "name": cpu.name(),
                    "usage": cpu.cpu_usage(),
                    "frequency_mhz": cpu.frequency()
                })
            })
            .collect();

        let cpu_name = self.system.cpus()
            .first()
            .map(|cpu| cpu.brand())
            .unwrap_or("N/A");

        let temperatures: Vec<Value> = self.components
            .iter()
            .map(|sensor| {
                json!({
                    "name": sensor.label(),
                    "temperature": sensor.temperature()
                        .filter(|t| t.is_finite())
                })
            })
            .collect();

        let disks: Vec<Value> = self.disks
            .iter()
            .map(|disk| {
                let total = disk.total_space();
                let available = disk.available_space();

                json!({
                    "name": disk.name().to_string_lossy(),
                    "mount": disk.mount_point().to_string_lossy(),
                    "is_system": is_system_disk(disk.mount_point()),
                    "total": total,
                    "available": available,
                    "used": total.saturating_sub(available)
                })
            })
            .collect();

        let mut download = 0u64;
        let mut upload = 0u64;
        let mut total_received = 0u64;
        let mut total_transmitted = 0u64;

        for (name, network) in &self.networks {
            if name == "lo" {
                continue;
            }

            download += network.received();
            upload += network.transmitted();
            total_received += network.total_received();
            total_transmitted += network.total_transmitted();
        }

        let memory_total = self.system.total_memory();
        let memory_used = self.system.used_memory();

        json!({
            "cpu": {
                "name": cpu_name,
                "usage": self.system.global_cpu_usage(),
                "logical_cores": cpus.len(),
                "physical_cores": self.system.physical_core_count(),
                "cores": cpus
            },
            "memory": {
                "total": memory_total,
                "used": memory_used,
                "available": self.system.available_memory()
            },
            "swap": {
                "total": self.system.total_swap(),
                "used": self.system.used_swap()
            },
            "temperatures": temperatures,
            "native": native::snapshot(),
            "disks": disks,
            "network": {
                "download_bps": download as f64 / elapsed,
                "upload_bps": upload as f64 / elapsed,
                "total_received": total_received,
                "total_transmitted": total_transmitted
            },
            "system": {
                "os": System::long_os_version(),
                "system_drive": std::env::var("SystemDrive").ok(),
                "kernel": System::kernel_version(),
                "uptime": System::uptime()
            }
        })
    }
}


use std::sync::Arc;
use std::time::Duration;
use tauri::Manager;

struct Latest(Arc<Mutex<Option<Value>>>);

#[tauri::command]
fn get_metrics(
    state: tauri::State<'_, Latest>
) -> Result<Value, String> {
    state.inner().0.lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or_else(|| "Initializing sensors".to_string())
}

#[tauri::command]
fn set_compact(
    window: tauri::WebviewWindow,
    compact: bool
) -> Result<(), String> {
    let (min_w, min_h, w, h) = if compact {
        (360.0, 340.0, 400.0, 360.0)
    } else {
        (420.0, 380.0, 1200.0, 800.0)
    };

    window.unmaximize().map_err(|e| e.to_string())?;

    window.set_min_size(Some(
        tauri::LogicalSize::new(min_w, min_h)
    )).map_err(|e| e.to_string())?;

    window.set_size(
        tauri::LogicalSize::new(w, h)
    ).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_pinned(
    window: tauri::WebviewWindow,
    pinned: bool
) -> Result<(), String> {
    window.set_always_on_top(pinned)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn hide_to_tray(
    window: tauri::WebviewWindow
) -> Result<(), String> {
    if window.app_handle()
        .tray_by_id("system-pulse").is_none()
    {
        return Err("System tray unavailable".into());
    }

    window.hide().map_err(|e| e.to_string())
}

fn create_tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::TrayIconBuilder;

    let show = MenuItem::with_id(
        app, "show", "Show System Pulse",
        true, None::<&str>
    )?;

    let quit = MenuItem::with_id(
        app, "quit", "Quit",
        true, None::<&str>
    )?;

    let menu = Menu::with_items(app, &[&show, &quit])?;

    let mut builder = TrayIconBuilder::with_id("system-pulse")
        .menu(&menu)
        .tooltip("System Pulse")
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| {
            match event.id.as_ref() {
                "show" => {
                    if let Some(window) =
                        app.get_webview_window("main")
                    {
                        let _ = window.show();
                        let _ = window.unminimize();
                        let _ = window.set_focus();
                    }
                }
                "quit" => app.exit(0),
                _ => {}
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;

    Ok(())
}



#[tauri::command]
fn open_external(
    app: tauri::AppHandle,
    destination: String
) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;


    #[cfg(target_os = "windows")]
    if destination == "pawnio" {
        let path = app.path().resource_dir()
            .map_err(|e| e.to_string())?
            .join("sensor-helper")
            .join("PawnIO_setup.exe");

        if !path.is_file() {
            return Err(
                "Bundled driver installer not found".into()
            );
        }

        return app.opener()
            .open_path(
                path.to_string_lossy().into_owned(),
                None::<&str>
            )
            .map_err(|e| e.to_string());
    }

    let url = match destination.as_str() {
        "twitter" => "https://x.com/NordByteLabs",
        "pawnio" => "https://pawnio.eu/",
        "ethereum" => "https://etherscan.io/address/0x850F8AEEce599C3CdC5Df9a76B76580DeEb05693",
        _ => return Err("Unknown destination".into()),
    };

    app.opener().open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}


fn main() {
    let latest = Arc::new(Mutex::new(None));
    let background = Arc::clone(&latest);

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Latest(latest))
        .setup(move |app| {
            #[cfg(target_os = "windows")]
            {
                if let Ok(dir) = app.path().resource_dir() {
                    native::start_sensor_helper(
                        dir.join("sensor-helper")
                           .join("PulseSensors.exe")
                    );
                }
            }

            if let Err(e) = create_tray(app) {
                eprintln!("System tray unavailable: {}", e);
            }

            let handle = app.handle().clone();
            let background = Arc::clone(&background);

            std::thread::spawn(move || {
                let mut monitor = Monitor::new();
                let mut alerts = alerts::Alerts::new(handle);

                std::thread::sleep(Duration::from_secs(1));

                loop {
                    let started = Instant::now();

                    let mut data = monitor.snapshot();
                    data["alerts"] = json!(alerts.check(&data));

                    if let Ok(mut state) = background.lock() {
                        *state = Some(data);
                    }

                    std::thread::sleep(
                        Duration::from_secs(1)
                            .saturating_sub(started.elapsed())
                    );
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_metrics,
            set_compact,
            set_pinned,
            open_external,
            hide_to_tray
        ])
        .run(tauri::generate_context!())
        .expect("Error running System Pulse");
}
