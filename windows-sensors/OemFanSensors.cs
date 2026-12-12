using System.Management;
using System.Runtime.InteropServices;
using Microsoft.Win32;
using Microsoft.Win32.SafeHandles;

internal static class OemFanSensors
{
    public static string Manufacturer =>
        Registry.GetValue(
            @"HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\BIOS",
            "SystemManufacturer", "")?.ToString() ?? "";

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode,
        SetLastError = true)]
    private static extern SafeFileHandle CreateFile(
        string name, uint access, uint share,
        IntPtr security, uint creation,
        uint flags, IntPtr template);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool DeviceIoControl(
        SafeFileHandle handle, uint code,
        byte[] input, uint inputSize,
        [Out] byte[] output, uint outputSize,
        out uint returned, IntPtr overlapped);

    private static List<(string Name, float Rpm)> ReadAsus()
    {
        var result = new List<(string, float)>();

        if (!Manufacturer.Contains(
            "ASUS", StringComparison.OrdinalIgnoreCase))
            return result;

        using var handle = CreateFile(
            @"\\.\ATKACPI",
            0x80000000u, 3,
            IntPtr.Zero, 3, 0,
            IntPtr.Zero);

        if (handle.IsInvalid)
            return result;

        var endpoints = new[]
        {
            (0x00110013u, "ASUS CPU Fan"),
            (0x00110014u, "ASUS GPU Fan"),
            (0x00110031u, "ASUS Middle Fan")
        };

        foreach (var (id, name) in endpoints)
        {
            var request = new byte[16];
            var response = new byte[16];

            BitConverter.GetBytes(0x53545344u)
                .CopyTo(request, 0);
            BitConverter.GetBytes(8u)
                .CopyTo(request, 4);
            BitConverter.GetBytes(id)
                .CopyTo(request, 8);

            if (!DeviceIoControl(
                handle, 0x0022240C,
                request, 16, response, 16,
                out var returned, IntPtr.Zero)
                || returned < 4)
                continue;

            uint raw = BitConverter.ToUInt32(response, 0);

            if ((raw & 0xFFFF0000u) != 0x10000u)
                continue;

            uint units = raw & 0xFFFFu;

            if (units <= 120)
                result.Add((name, units * 100f));
        }

        return result;
    }

    public static List<(string Name, float Rpm)> Read()
    {
        var result = new List<(string, float)>();

        try
        {
            result = ReadAsus();

            if (result.Count > 0)
                return result;
        }
        catch {}

        // Optional provider supplied by hardware manufacturers.
        // Never use requested or nominal fan speed as actual RPM.

        try
        {
            using var query = new ManagementObjectSearcher(
                @"root\cimv2",
                "SELECT Name, CurrentReading FROM CIM_Tachometer");

            using var rows = query.Get();

            foreach (ManagementObject row in rows)
            {
                using (row)
                {
                    if (row["CurrentReading"] == null)
                        continue;

                    var rpm = Convert.ToSingle(
                        row["CurrentReading"]);

                    if (float.IsFinite(rpm)
                        && rpm > 0 && rpm <= 20000)
                        result.Add((
                            row["Name"]?.ToString()
                                ?? "System Fan", rpm));
                }
            }
        }
        catch {}

        return result;
    }
}
