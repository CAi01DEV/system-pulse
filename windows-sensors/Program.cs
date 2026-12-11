using LibreHardwareMonitor.Hardware;
using System.Diagnostics;
using System.Text.Json;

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
                float.IsFinite(value))
                return value;
        }
    }

    return null;
}

var computer = new Computer
{
    IsCpuEnabled = true,
    IsGpuEnabled = true,
    IsStorageEnabled = true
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

        foreach (IHardware hardware in computer.Hardware)
        {
            try
            {
                hardware.Update();
                devices.Add(hardware);
            }
            catch {}
        }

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
            cpu_temperature = Pick(
                cpu, SensorType.Temperature,
                "Core (Tctl/Tdie)",
                "Core (Tdie)",
                "CPU Package",
                "Core Max"),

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
