using LibreHardwareMonitor.Hardware;
using System.Diagnostics;
using System.Text.Json;
using System.Security.Principal;
using LibreHardwareMonitor.PawnIo;

static double? Pick(
    IHardware? hardware,
    SensorType type,
    params string[] names)
{
    if (hardware == null)
        return null;

    foreach (string name in names)
    {
        foreach (ISensor sensor in hardware.Sensors)
        {
            if (sensor.SensorType != type ||
                !sensor.Name.Equals(
                    name, StringComparison.OrdinalIgnoreCase))
                continue;

            if (sensor.Value is float value &&
                float.IsFinite(value) &&
                (type != SensorType.Temperature ||
                 (value > 0 && value <= 150)))
                return value;
        }
    }

    return null;
}


static void Collect(
    IHardware hardware,
    List<IHardware> devices)
{
    try
    {
        hardware.Update();
        devices.Add(hardware);
    }
    catch {}

    foreach (var child in hardware.SubHardware)
        Collect(child, devices);
}

static bool IsAdministrator()
{
    using var identity = WindowsIdentity.GetCurrent();
    return new WindowsPrincipal(identity)
        .IsInRole(WindowsBuiltInRole.Administrator);
}

var computer = new Computer
{
    IsCpuEnabled = true,
    IsGpuEnabled = true,
    IsStorageEnabled = true,
    IsMotherboardEnabled = true
};

Process? parent = null;

if (args.Length > 0 &&
    int.TryParse(args[0], out int pid))
{
    try
    {
        parent = Process.GetProcessById(pid);
    }
    catch
    {
        return;
    }
}

try
{
    computer.Open();

    while (parent == null || !parent.HasExited)
    {
        var devices = new List<IHardware>();


        foreach (var hardware in computer.Hardware)
            Collect(hardware, devices);

        var temperatures = devices
            .SelectMany(h => h.Sensors.Select(sensor =>
                new { hardware = h, sensor }))
            .Where(x =>
                x.sensor.SensorType == SensorType.Temperature &&
                x.sensor.Value.HasValue &&
                float.IsFinite(x.sensor.Value.Value) &&
                x.sensor.Value.Value > 0 &&
                x.sensor.Value.Value <= 150)
            .Select(x => new
            {
                name = x.hardware.Name + " - " + x.sensor.Name,
                temperature = x.sensor.Value
            })
            .ToArray();

        var fans = devices
            .SelectMany(h => h.Sensors.Select(sensor =>
                new { hardware = h, sensor }))
            .Where(x =>
                x.sensor.SensorType == SensorType.Fan &&
                x.sensor.Value.HasValue &&
                float.IsFinite(x.sensor.Value.Value) &&
                x.sensor.Value.Value >= 0)
            .Select(x => new
            {
                name = x.hardware.Name + " - " + x.sensor.Name,
                rpm = x.sensor.Value
            })
            .ToArray();

        var cpu = devices.FirstOrDefault(h =>
            h.HardwareType == HardwareType.Cpu);

        var gpu = devices.FirstOrDefault(h =>
            h.HardwareType == HardwareType.GpuAmd ||
            h.HardwareType == HardwareType.GpuNvidia ||
            h.HardwareType == HardwareType.GpuIntel);

        var disk = devices.FirstOrDefault(h =>
            h.HardwareType == HardwareType.Storage &&
            (h.Identifier.ToString().Contains(
                "nvme", StringComparison.OrdinalIgnoreCase) ||
             h.GetType().Name.Contains(
                "nvme", StringComparison.OrdinalIgnoreCase)));

        var result = new
        {
            temperatures,
            fans,
            sensor_status = temperatures.Length > 0
                ? "Sensors available"
                : !PawnIo.IsInstalled
                    ? "PawnIO driver not installed"
                    : !IsAdministrator()
                        ? "Administrator access may be required"
                        : "No compatible temperature sensors",

            pawnio_installed = PawnIo.IsInstalled,
            administrator = IsAdministrator(),
            detected_devices = devices.Count,
            cpu_temperature = Pick(
                cpu, SensorType.Temperature,
                "Core (Tctl/Tdie)",
                "Core (Tdie)",
                "Core (Tctl)",
                "CPU (Tctl/Tdie)",
                "CPU Package",
                "Core Max",
                "Core (Max)",
                "CPU Core"),

            gpu_temperature = Pick(
                gpu, SensorType.Temperature,
                "GPU Core"),

            disk_temperature = Pick(
                disk, SensorType.Temperature,
                "Composite Temperature",
                "Temperature",
                "Temperature 1"),

            gpu = new
            {
                name = gpu?.Name,

                usage = Pick(
                    gpu, SensorType.Load,
                    "GPU Core"),

                clock_mhz = Pick(
                    gpu, SensorType.Clock,
                    "GPU Core"),

                memory_clock_mhz = Pick(
                    gpu, SensorType.Clock,
                    "GPU Memory"),

                power_w = Pick(
                    gpu, SensorType.Power,
                    "GPU Package",
                    "GPU Power")
            }
        };

        Console.WriteLine(JsonSerializer.Serialize(result));
        Console.Out.Flush();

        Thread.Sleep(2000);
    }
}
finally
{
    computer.Close();
    parent?.Dispose();
}
