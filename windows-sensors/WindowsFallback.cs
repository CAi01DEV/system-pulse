using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Management;
using System.Threading.Tasks;

internal static class WindowsFallback
{
    [StructLayout(LayoutKind.Sequential,
        CharSet = CharSet.Unicode)]
    private struct DisplayDevice
    {
        public uint Size;

        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string Name;

        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)]
        public string Description;

        public uint Flags;

        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)]
        public string Id;

        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)]
        public string Key;
    }

    [StructLayout(LayoutKind.Sequential,
        CharSet = CharSet.Unicode)]
    private struct OpenAdapter
    {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string DeviceName;

        public uint Handle;
        public uint LuidLow;
        public int LuidHigh;
        public uint SourceId;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct QueryAdapter
    {
        public uint Handle;
        public uint Type;
        public IntPtr Data;
        public uint Size;
    }

    [StructLayout(LayoutKind.Explicit, Size = 64)]
    private struct PerformanceData
    {
        [FieldOffset(0)]
        public uint PhysicalAdapterIndex;

        [FieldOffset(48)]
        public uint FanRPM;

        [FieldOffset(56)]
        public uint Temperature;
    }

    [DllImport("user32.dll",
        EntryPoint = "EnumDisplayDevicesW",
        CharSet = CharSet.Unicode,
        ExactSpelling = true)]
    private static extern bool EnumDisplayDevices(
        string? device,
        uint index,
        ref DisplayDevice result,
        uint flags);

    [DllImport("gdi32.dll")]
    private static extern int
        D3DKMTOpenAdapterFromGdiDisplayName(
            ref OpenAdapter adapter);

    [DllImport("gdi32.dll")]
    private static extern int D3DKMTQueryAdapterInfo(
        ref QueryAdapter query);

    [DllImport("gdi32.dll")]
    private static extern int D3DKMTCloseAdapter(
        ref uint handle);

    public static double? AmdTemperature()
    {
        try
        {
            for (uint i = 0; i < 32; i++)
            {
                var display = new DisplayDevice
                {
                    Size = (uint)Marshal.SizeOf<DisplayDevice>()
                };

                if (!EnumDisplayDevices(
                    null, i, ref display, 0))
                    break;

                if ((display.Flags & 1) == 0 ||
                    !display.Id.Contains(
                        "VEN_1002",
                        StringComparison.OrdinalIgnoreCase))
                    continue;

                var adapter = new OpenAdapter
                {
                    DeviceName = display.Name
                };

                if (D3DKMTOpenAdapterFromGdiDisplayName(
                    ref adapter) != 0)
                    continue;

                IntPtr buffer = IntPtr.Zero;

                try
                {
                    int size = Marshal.SizeOf<PerformanceData>();

                    buffer = Marshal.AllocHGlobal(size);

                    Marshal.StructureToPtr(
                        new PerformanceData(),
                        buffer, false);

                    var query = new QueryAdapter
                    {
                        Handle = adapter.Handle,
                        Type = 62,
                        Data = buffer,
                        Size = (uint)size
                    };

                    if (D3DKMTQueryAdapterInfo(
                        ref query) == 0)
                    {
                        var data =
                            Marshal.PtrToStructure<PerformanceData>(
                                buffer);

                        double temperature =
                            data.Temperature / 10.0;

                        if (temperature > 0 &&
                            temperature <= 150)
                            return temperature;
                    }
                }
                finally
                {
                    if (buffer != IntPtr.Zero)
                        Marshal.FreeHGlobal(buffer);

                    uint handle = adapter.Handle;
                    D3DKMTCloseAdapter(ref handle);
                }
            }
        }
        catch {}

        return null;
    }

    // Read-only ASUS firmware monitoring.

    private static Task<List<(string Name, float Rpm)>>?
        fanTask;

    private static List<(string Name, float Rpm)>
        cachedFans = new();

    private static DateTime lastRead = DateTime.MinValue;
    private static DateTime lastRequest = DateTime.MinValue;

    private static List<(string Name, float Rpm)>
        ReadAsusFans()
    {
        var fans = new List<(string, float)>();

        try
        {
            using var searcher =
                new ManagementObjectSearcher(
                    @"root\wmi",
                    "SELECT * FROM AsusAtkWmi_WMNB");

            using var objects = searcher.Get();

            foreach (ManagementObject device in objects)
            {
                using (device)
                {
                    var identifiers = new[]
                    {
                        (0x00110013u, "ASUS CPU Fan"),
                        (0x00110014u, "ASUS GPU Fan"),
                        (0x00110031u, "ASUS Middle Fan")
                    };

                    foreach (var (id, name) in identifiers)
                    {
                        try
                        {
                            using var input =
                                device.GetMethodParameters("DSTS");

                            var parameters = input.Properties
                                .Cast<PropertyData>().ToArray();

                            var parameter = parameters.FirstOrDefault(
                                p => p.Name.Equals("device_id",
                                    StringComparison.OrdinalIgnoreCase));

                            if (parameter == null &&
                                parameters.Length == 1)
                                parameter = parameters[0];

                            if (parameter == null)
                                continue;

                            input[parameter.Name] = id;

                            using var output =
                                device.InvokeMethod(
                                    "DSTS", input, null);

                            if (output == null ||
                                output["device_status"] == null)
                                continue;

                            uint value = Convert.ToUInt32(
                                output["device_status"]);

                            if (value == 0xFFFFFFFE ||
                                value == 0xFFFFFFFF ||
                                (value & 0x10000) == 0)
                                continue;

                            uint rpm =
                                (value & 0xFFFF) * 100;

                            if (rpm <= 20000)
                                fans.Add((name, rpm));
                        }
                        catch {}
                    }

                    if (fans.Count > 0)
                        break;
                }
            }
        }
        catch {}

        return fans.Count > 0
            ? fans : OemFanSensors.Read();
    }

    public static List<(string Name, float Rpm)> AsusFans()
    {
        var now = DateTime.UtcNow;

        if (fanTask != null && fanTask.IsCompleted)
        {
            if (fanTask.IsCompletedSuccessfully)
            {
                cachedFans = fanTask.Result;
                lastRead = now;
            }

            fanTask = null;
        }

        if (fanTask == null &&
            (now - lastRequest).TotalSeconds >= 5)
        {
            lastRequest = now;
            fanTask = Task.Run(ReadAsusFans);
        }

        return (now - lastRead).TotalSeconds <= 15
            ? cachedFans : new();
    }
}
