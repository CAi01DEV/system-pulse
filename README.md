# SYSTEM PULSE

### Your system at a glance.

![Version](https://img.shields.io/badge/version-0.1.0--alpha-0891b2)
![Linux](https://img.shields.io/badge/Linux-Available-22c55e)
![Windows](https://img.shields.io/badge/Windows-Experimental-3b82f6)
![License](https://img.shields.io/badge/license-MIT-blue)

System Pulse is a simple desktop application that lets you see what is happening on your computer in real time. Iwanted a system monitor that was easy to read, useful and not overloaded with unnecessary features. Open it, check your hardware, and get back to whatever you were doing.

## Features

- CPU usage, frequency and individual threads
- GPU monitoring
- CPU, GPU and NVMe temperatures
- RAM and swap usage
- Storage capacity
- Network upload and download speeds
- Battery monitoring
- Real-time activity graphs
- Critical hardware alerts
- Compact mode
- Always on top
- System tray monitoring
- Clean dark interface

Sensor availability depends on your hardware, operating system and permissions. Unavailable measurements are displayed as N/A.

## Philosophy

System Pulse is a monitor, not a system optimizer. It does not change your hardware settings, terminate processes, modify system configurations or perform automatic maintenance.

- No ads
- No accounts
- No subscriptions
- No telemetry
- No background network connections initiated by the app

Everything is monitored locally.

## Downloads

[Download System Pulse](https://github.com/CAi01DEV/system-pulse/releases)

### Linux

Available for x86_64 systems:

| Format | Intended distributions |
| --- | --- |
| DEB | Ubuntu, Linux Mint, Debian and derivatives |
| RPM | Fedora and compatible distributions |
| AppImage | Compatible Linux distributions |

The AppImage has been tested on Linux Mint. Compatibility with other distributions may depend on system libraries and hardware drivers.

### Windows

Experimental builds are available for Windows x64. The first Windows version has been tested successfully, except for hardware temperature monitoring. Expanded Windows sensor support is under development. Windows installers are currently unsigned.

## Installation

### Linux AppImage

Download the AppImage and make it executable:

    chmod +x System-Pulse-0.1.0-linux-x64.AppImage
    ./System-Pulse-0.1.0-linux-x64.AppImage

### Debian / Ubuntu / Linux Mint

    sudo apt install ./System-Pulse-0.1.0-linux-x64.deb

### Fedora

    sudo dnf install ./System-Pulse-0.1.0-linux-x64.rpm

### Windows

Download and run the EXE or MSI installer from the Releases section. Verify the downloaded files using the provided SHA-256 checksums before installation.


## Windows hardware sensors

Some hardware temperature and fan sensors require
the optional PawnIO driver.

Download the official signed edition from:
https://pawnio.eu/

After installing PawnIO, restart System Pulse.
Some sensors may also require administrator permissions.

System Pulse does not install hardware drivers
automatically or disable Windows security protections.

Unsupported sensors are displayed as N/A.

## Technology

- Rust
- Tauri 2
- Sysinfo
- HTML, CSS and JavaScript
- Native Linux hardware sensors
- Windows hardware monitoring APIs

The experimental Windows sensor engine uses LibreHardwareMonitor.

## Build from source

The original Linux source archive is available with the Linux release.With the required Rust, Tauri and system dependencies installed:

    cargo tauri dev

To build Linux distribution packages:

    cargo tauri build --bundles deb,rpm,appimage

Windows builds are generated using GitHub Actions.

## Project status

System Pulse is currently in Alpha.

Bug reports, hardware compatibility reports and constructive feedback are welcome.

## Support

System Pulse is free and open source. If you find it useful and would like to support
independent software development, you can buy me a coffee through an optional Ethereum donation.

Ethereum (ETH):
0x850F8AEEce599C3CdC5Df9a76B76580DeEb05693
## Developer **NordByte Labs**
Follow development on X:
https://x.com/NordByteLabs

## License

System Pulse's original source code is licensed under the MIT License.
Third-party libraries remain subject to their respective licenses.
LibreHardwareMonitor:
https://github.com/LibreHardwareMonitor/LibreHardwareMonitor

---

SYSTEM PULSE
2026 NordByte Labs.
Independent Software. Built for Freedom.


## Bundled PawnIO installer

Windows packages include the original PawnIO 2.2.0
installer as an optional hardware monitoring dependency.

Users can launch it directly from System Pulse.
Installation requires explicit consent.

Select the official signed edition. Restart System Pulse
after installation. Administrator access may be required
for certain sensors.

PawnIO retains its own licensing and copyright.
https://pawnio.eu/

System Pulse never disables Windows security protections.
