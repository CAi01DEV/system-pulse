const { invoke } = window.__TAURI__.core;

const $ = id => document.getElementById(id);
const valid = n => typeof n === "number" && Number.isFinite(n);

const text = (id, value) => {
    $(id).textContent = value ?? "N/A";
};

const percent = n => valid(n) ? n.toFixed(1) + "%" : "N/A";
const temp = n => valid(n) ? n.toFixed(1) + "°C" : "N/A";
const mhz = n => valid(n) ? Math.round(n) + " MHz" : "N/A";

const ratio = (used, total) =>
    valid(used) && valid(total) && total > 0
    ? used / total * 100 : null;

function bytes(n) {
    if (!valid(n) || n < 0) return "N/A";

    const units = ["B", "KiB", "MiB", "GiB", "TiB"];
    let i = 0;

    while (n >= 1024 && i < units.length - 1) {
        n /= 1024;
        i++;
    }

    return n.toFixed(i === 0 ? 0 : 1) + " " + units[i];
}

function bar(id, value) {
    const n = valid(value)
        ? Math.max(0, Math.min(100, value)) : 0;

    $(id).style.width = n + "%";

    $(id).style.background = n >= 90 ? "#f87171"
        : n >= 80 ? "#fbbf24" : "#22d3ee";
}

function duration(n) {
    if (!valid(n)) return "N/A";

    const days = Math.floor(n / 86400);
    const hours = Math.floor(n % 86400 / 3600);
    const mins = Math.floor(n % 3600 / 60);

    return `${days}d ${hours}h ${mins}m`;
}

function rows(id, values) {
    const el = $(id);
    el.replaceChildren();

    for (const [name, value] of values) {
        const row = document.createElement("div");
        row.className = "data-row";

        const a = document.createElement("span");
        const b = document.createElement("span");

        a.textContent = name;
        b.textContent = value ?? "N/A";

        row.append(a, b);
        el.append(row);
    }
}

const history = [];

function graph(cpu, ram, gpu) {
    const now = performance.now();

    history.push({ now, cpu, ram, gpu });

    while (history.length && history[0].now < now - 60000) {
        history.shift();
    }

    for (const key of ["cpu", "ram", "gpu"]) {
        const segments = [];
        let current = [];

        for (const sample of history) {
            if (!valid(sample[key])) {
                if (current.length) segments.push(current);
                current = [];
                continue;
            }

            const x = 600 - (now - sample.now) / 100;
            const y = 155 - Math.min(100,
                Math.max(0, sample[key])) * 1.5;

            current.push(`${x},${y}`);
        }

        if (current.length) segments.push(current);

        $(key + "Line").setAttribute(
            "points",
            (segments.at(-1) || []).join(" ")
        );
    }
}

function renderHardware(d, n, g) {
    rows("systemInfo", [
        ["Operating system", d.system.os],
        ["Kernel", d.system.kernel],
        ["Processor", d.cpu.name],
        ["Physical cores", d.cpu.physical_cores],
        ["Logical threads", d.cpu.logical_cores],
        ["Uptime", duration(d.system.uptime)]
    ]);

    const cores = $("cores");
    cores.replaceChildren();

    for (const c of d.cpu.cores) {
        const el = document.createElement("div");
        el.className = "core";

        const title = document.createElement("div");
        title.textContent = c.name.toUpperCase();

        const usage = document.createElement("div");
        usage.textContent = percent(c.usage);

        const track = document.createElement("div");
        track.className = "bar";

        const fill = document.createElement("i");
        fill.style.width = valid(c.usage)
            ? Math.min(100, Math.max(0, c.usage)) + "%"
            : "0%";

        const clock = document.createElement("small");
        clock.textContent = mhz(c.frequency_mhz);

        track.append(fill);
        el.append(title, usage, track, clock);
        cores.append(el);
    }

    rows("gpuInfo", [
        ["Adapter", g.name],
        ["Utilization", percent(g.usage)],
        ["Temperature", temp(n.gpu_temperature)],
        ["Core frequency", mhz(g.clock_mhz)],
        ["Memory frequency", mhz(g.memory_clock_mhz)],
        ["VRAM used", bytes(g.vram_used)],
        ["VRAM total", bytes(g.vram_total)],
        [n.sensor_status ? "Shared GPU memory used" : "GTT used",
            bytes(g.shared_used)],
        [n.sensor_status ? "Shared GPU memory limit" : "GTT total",
            bytes(g.shared_total)]
    ]);


    const nativeTemperatures =
        Array.isArray(n.temperatures)
            ? n.temperatures : d.temperatures;

    const sensorRows = nativeTemperatures
        .filter(s => valid(s.temperature)
            && (!n.sensor_status || s.temperature > 0))
        .map(s => [s.name, temp(s.temperature)]);

    if (n.sensor_status) {
        sensorRows.unshift([
            "Sensor engine",
            n.sensor_status
        ]);
    }

    if (typeof n.pawnio_installed === "boolean") {
        sensorRows.push([
            "PawnIO driver",
            n.pawnio_installed ? "Installed" : "Not installed"
        ]);
    }

    if (typeof n.administrator === "boolean") {
        sensorRows.push([
            "Administrator access",
            n.administrator ? "Yes" : "No"
        ]);
    }


    if (Array.isArray(n.sensor_diagnostics)) {
        for (const diagnostic of n.sensor_diagnostics) {
            sensorRows.push([
                "Sensor diagnostic",
                String(diagnostic)
            ]);
        }
    }

    rows("sensors", sensorRows.length
        ? sensorRows
        : [["Temperature", "N/A"]]);

    rows("fans", n.fans?.length
        ? n.fans.map(f => [f.name, f.rpm + " RPM"])
        : [["Fan speed", "N/A"]]);

    rows("drives", d.disks
        .filter(disk => !/loop|zram/.test(disk.name)
            && !disk.mount.startsWith("/snap/"))
        .map(disk => [
            disk.mount,
            `${bytes(disk.used)} / ${bytes(disk.total)}`
        ]));
}

function render(d) {
    const n = d.native || {};
    const g = n.gpu || {};
    const b = n.battery || {};

    // Windows sensor access

    const missingTemperature = [
        n.cpu_temperature,
        n.gpu_temperature,
        n.disk_temperature
    ].some(v => !valid(v) || v <= 0);

    const sensorPanel = $("sensorAccess");

    sensorPanel.hidden =
        n.pawnio_installed !== false ||
        !missingTemperature;

    $("pawnioButton").hidden = true;

    if (!sensorPanel.hidden) {
        if (n.pawnio_installed === false) {
            text("sensorAccessMessage",
                "PawnIO is not installed. Some hardware sensors are unavailable.");

            text("sensorAccessHint",
                "Use the bundled official installer, then restart System Pulse.");

            $("pawnioButton").hidden = false;

        } else if (n.administrator === false) {
            text("sensorAccessMessage",
                "Some hardware sensors may require administrator permissions.");

            text("sensorAccessHint",
                "Close System Pulse and try Run as administrator.");

        } else {
            text("sensorAccessMessage",
                "Some hardware sensors are currently unavailable.");

            text("sensorAccessHint",
                "Check Hardware for sensor diagnostics.");
        }
    }



    // Thermal Monitor
    text("thermalCpu", temp(n.cpu_temperature));
    text("thermalGpu", temp(n.gpu_temperature));
    text("thermalDisk", temp(n.disk_temperature));


    const ram = ratio(d.memory.used, d.memory.total);
    const swap = ratio(d.swap.used, d.swap.total);
    const disk = d.disks.find(v => v.is_system === true);
    const storage = ratio(disk?.used, disk?.total);

    const frequencies = d.cpu.cores
        .map(c => c.frequency_mhz)
        .filter(valid);

    const average = frequencies.length
        ? frequencies.reduce((a,b) => a+b, 0)
          / frequencies.length : null;

    text("cpu", percent(d.cpu.usage));
    text("cpuName", d.cpu.name);
    text("cpuDetails",
        `${temp(n.cpu_temperature)} · ${mhz(average)}`);
    bar("cpuBar", d.cpu.usage);

    text("gpu", percent(g.usage));
    text("gpuName", g.name || "Graphics adapter");
    text("gpuDetails",
        [
            valid(n.gpu_temperature)
                ? temp(n.gpu_temperature) : null,
            valid(g.vram_used)
                ? bytes(g.vram_used) + " dedicated" : null,
            valid(g.shared_used)
                ? bytes(g.shared_used) + " shared" : null
        ].filter(Boolean).join(" · ") || "Sensors unavailable");
    bar("gpuBar", g.usage);

    text("ram", percent(ram));
    text("ramDetails",
        `${bytes(d.memory.used)} / ${bytes(d.memory.total)}`);
    text("ramFree", `${bytes(d.memory.available)} available`);
    bar("ramBar", ram);

    text("disk", percent(storage));
    text("diskDetails",
        `${bytes(disk?.used)} / ${bytes(disk?.total)}`);
    text("diskTemp",
        `System drive · ${disk?.mount || "N/A"} · ${temp(n.disk_temperature)}`);
    bar("diskBar", storage);

    text("download",
        "↓ " + bytes(d.network.download_bps) + "/s");
    text("upload",
        "↑ " + bytes(d.network.upload_bps) + "/s");
    text("networkTotal",
        `RX ${bytes(d.network.total_received)} · TX ${bytes(d.network.total_transmitted)}`);

    text("battery", percent(b.level));
    text("batteryStatus", b.status);
    text("batteryPower", valid(b.power_w)
        ? `Battery power: ${b.power_w.toFixed(1)} W`
        : "Battery power: N/A");

    bar("batteryBar", b.level);

    const batteryColor = !valid(b.level) ? "#91a1b7"
        : b.level <= 10 ? "#f87171"
        : b.level <= 20 ? "#fbbf24"
        : "#4ade80";

    $("batteryBar").style.background = batteryColor;
    $("battery").style.color = batteryColor;

    if ($("miniBattery")) {
        $("miniBattery").style.color = batteryColor;
    }


    text("swap", percent(swap));
    text("swapDetails",
        `${bytes(d.swap.used)} / ${bytes(d.swap.total)}`);
    bar("swapBar", swap);

    text("uptime", "Uptime: " + duration(d.system.uptime));


    // Compact view and thermal warnings

    text("miniCpu", percent(d.cpu.usage));
    text("miniGpu", percent(g.usage));
    text("miniDisk", percent(storage));
    text("miniRam", percent(ram));
    text("miniBattery", percent(b.level));

    text("miniDownload", "↓ " + bytes(d.network.download_bps) + "/s");
    text("miniUpload", "↑ " + bytes(d.network.upload_bps) + "/s");

    const thermalValues = [
        ["miniCpuTemp", "thermalCpu", n.cpu_temperature, 80, 90],
        ["miniGpuTemp", "thermalGpu", n.gpu_temperature, 80, 90],
        ["miniDiskTemp", "thermalDisk", n.disk_temperature, 65, 75]
    ];

    for (const [mini, full, value, warm, hot] of thermalValues) {
        text(mini, temp(value));

        const color = !valid(value) ? "#91a1b7"
            : value >= hot ? "#f87171"
            : value >= warm ? "#fbbf24"
            : "#22d3ee";

        $(mini).style.color = color;

        if ($(full)) {
            $(full).style.color = color;
        }
    }

    const alerts = d.alerts || [];
    $("alertBanner").hidden = alerts.length === 0;
    text("alertBanner", alerts.length
        ? "⚠ " + alerts.join(" · ")
        : "");

    graph(d.cpu.usage, ram, g.usage);

    if (!$("hardware").hidden) {
        renderHardware(d, n, g);
    }
}

document.querySelectorAll("nav button").forEach(button => {
    button.addEventListener("click", () => {
        document.querySelectorAll("nav button").forEach(b =>
            b.classList.toggle("active", b === button));

        for (const page of ["overview", "hardware"]) {
            $(page).hidden = page !== button.dataset.page;
        }
    });
});

async function update() {
    try {
        const data = await invoke("get_metrics");
        render(data);
        text("status", "● LIVE");
        $("status").style.color = "#4ade80";
    } catch (error) {
        text("status", "● Monitoring error");
        $("status").style.color = "#f87171";
        console.error(error);
    } finally {
        setTimeout(update, 1000);
    }
}

setTimeout(update, 1000);

// Window controls

let compactMode = false;
let pinnedMode = false;

$("compactButton").addEventListener("click", async () => {
    try {
        await invoke("set_compact", {
            compact: !compactMode
        });

        compactMode = !compactMode;

        document.body.classList.toggle(
            "compact", compactMode
        );

        $("compactView").hidden = !compactMode;

        $("compactButton").textContent =
            compactMode ? "Expand" : "Compact";

        $("compactButton").classList.toggle(
            "selected", compactMode
        );
    } catch (error) {
        console.error(error);
        $("compactButton").title = String(error);
    }
});

$("pinButton").addEventListener("click", async () => {
    try {
        await invoke("set_pinned", {
            pinned: !pinnedMode
        });

        pinnedMode = !pinnedMode;

        $("pinButton").classList.toggle(
            "selected", pinnedMode
        );

        $("pinButton").textContent =
            pinnedMode ? "Pinned" : "Pin";
    } catch (error) {
        console.error(error);
        $("pinButton").title = String(error);
    }
});

$("trayButton").addEventListener("click", async () => {
    try {
        await invoke("hide_to_tray");
    } catch (error) {
        console.error(error);
        $("trayButton").textContent = "Unavailable";
        $("trayButton").title = String(error);
    }
});

// NordByte Labs links

document.querySelectorAll("[data-external]")
    .forEach(link => {
        link.addEventListener("click", async event => {
            event.preventDefault();

            try {
                await invoke("open_external", {
                    destination: link.dataset.external
                });
                text("developerStatus", "");
            } catch (error) {
                text("developerStatus", String(error));
            }
        });
    });

$("copyEth").addEventListener("click", async () => {
    const field = $("ethAddress");
    let copied = false;

    try {
        await navigator.clipboard.writeText(field.value);
        copied = true;
    } catch (error) {
        field.focus();
        field.select();

        try {
            copied = document.execCommand("copy");
        } catch (_) {}
    }

    $("copyEth").textContent = copied ? "Copied!" : "Copy";

    text("developerStatus", copied
        ? "Ethereum address copied."
        : "Press Ctrl+C to copy the selected address.");

    setTimeout(() => {
        $("copyEth").textContent = "Copy";
    }, 2000);
});

// Minimal donation panel

$("donationToggle").addEventListener("click", () => {
    const panel = $("donationPanel");

    panel.hidden = !panel.hidden;

    $("donationToggle").setAttribute(
        "aria-expanded", String(!panel.hidden)
    );
});


 $("pawnioButton").addEventListener("click", async () => {
    try {
        await invoke("open_external", {
            destination: "pawnio"
        });
    } catch (error) {
        text("sensorAccessHint", String(error));
    }
});
