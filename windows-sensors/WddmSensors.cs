using System.Runtime.InteropServices;

internal static class WddmSensors
{
    [StructLayout(LayoutKind.Sequential)]
    private struct AdapterInfo
    {
        public uint Handle;
        public uint LuidLow;
        public int LuidHigh;
        public uint Sources;
        public int PresentRegions;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct AdapterList
    {
        public uint Count;
        public IntPtr Adapters;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Query
    {
        public uint Handle;
        public uint Type;
        public IntPtr Data;
        public uint Size;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct PerformanceData
    {
        public uint PhysicalAdapterIndex;
        public ulong MemoryFrequency;
        public ulong MaxMemoryFrequency;
        public ulong MaxMemoryFrequencyOC;
        public ulong MemoryBandwidth;
        public ulong PCIEBandwidth;
        public uint FanRPM;
        public uint Power;
        public uint Temperature;
        public byte PowerStateOverride;
    }

    [DllImport("gdi32.dll")]
    private static extern int D3DKMTEnumAdapters2(
        ref AdapterList adapters);

    [DllImport("gdi32.dll")]
    private static extern int D3DKMTQueryAdapterInfo(
        ref Query query);

    [DllImport("gdi32.dll")]
    private static extern int D3DKMTCloseAdapter(
        ref uint handle);

    private static string AdapterName(uint handle)
    {
        const int size = 260 * 2 * 4;
        IntPtr buffer = Marshal.AllocHGlobal(size);

        try
        {
            Marshal.Copy(new byte[size], 0, buffer, size);

            var query = new Query
            {
                Handle = handle,
                Type = 8,
                Data = buffer,
                Size = size
            };

            if (D3DKMTQueryAdapterInfo(ref query) != 0)
                return "";

            return (Marshal.PtrToStringUni(buffer, 260)
                ?? "").Split('\0')[0].Trim();
        }
        finally
        {
            Marshal.FreeHGlobal(buffer);
        }
    }


    private static uint? QueryNumber(
        uint handle, uint type, int size, int offset)
    {
        IntPtr buffer = Marshal.AllocHGlobal(size);

        try
        {
            Marshal.Copy(new byte[size], 0, buffer, size);

            var query = new Query
            {
                Handle = handle,
                Type = type,
                Data = buffer,
                Size = (uint)size
            };

            if (D3DKMTQueryAdapterInfo(ref query) != 0)
                return null;

            return unchecked(
                (uint)Marshal.ReadInt32(buffer, offset));
        }
        finally
        {
            Marshal.FreeHGlobal(buffer);
        }
    }

    public static string Normalize(string name)
    {
        return new string(name.ToLowerInvariant()
            .Replace("(tm)", "")
            .Replace("(r)", "")
            .Where(char.IsLetterOrDigit).ToArray());
    }

    public static List<(
        string Name,
        double? Temperature,
        float? Rpm,
        string Status,
        uint Vendor)> Read()
    {
        var result = new List<(
            string, double?, float?, string, uint)>();

        IntPtr buffer = IntPtr.Zero;
        var handles = new List<uint>();

        try
        {
            var list = new AdapterList();

            int status = D3DKMTEnumAdapters2(ref list);

            if ((status != 0 &&
                status != unchecked((int)0xC0000023)) ||
                list.Count == 0 ||
                list.Count > 4096)
            {
                result.Add((
                    "WDDM", null, null,
                    $"Enumeration: 0x{status:X8}", 0));
                return result;
            }

            int size = Marshal.SizeOf<AdapterInfo>();

            buffer = Marshal.AllocHGlobal(
                checked(size * (int)list.Count));

            list.Adapters = buffer;

            status = D3DKMTEnumAdapters2(ref list);

            if (status != 0)
            {
                result.Add((
                    "WDDM", null, null,
                    $"Enumeration: 0x{status:X8}", 0));
                return result;
            }

            for (int i = 0; i < list.Count; i++)
            {
                var info = Marshal.PtrToStructure<AdapterInfo>(
                    IntPtr.Add(buffer, i * size));

                handles.Add(info.Handle);
            }

            foreach (uint handle in handles)
            {
                string name = AdapterName(handle);

                if (string.IsNullOrWhiteSpace(name))
                    name = $"WDDM adapter {handle}";

                // Query physical adapter count and PCI vendor.
                uint? physicalCount = QueryNumber(
                    handle, 30, 4, 0);

                uint vendor = physicalCount.GetValueOrDefault(1) == 1
                    ? QueryNumber(handle, 31, 28, 4) ?? 0
                    : 0;

                uint? adapterType = QueryNumber(handle, 15, 4, 0);
                if (adapterType.HasValue &&
                    (adapterType.Value & 4u) != 0)
                    continue;

                if (physicalCount.HasValue &&
                    physicalCount.Value > 1)
                {
                    result.Add((
                        name, null, null,
                        "Linked physical adapters: ambiguous",
                        0));
                    continue;
                }

                int perfSize =
                    Marshal.SizeOf<PerformanceData>();

                IntPtr perf = Marshal.AllocHGlobal(perfSize);

                try
                {
                    Marshal.Copy(
                        new byte[perfSize], 0, perf, perfSize);

                    var query = new Query
                    {
                        Handle = handle,
                        Type = 62,
                        Data = perf,
                        Size = (uint)perfSize
                    };

                    status = D3DKMTQueryAdapterInfo(ref query);

                    if (status != 0)
                    {
                        result.Add((
                            name, null, null,
                            $"Query: 0x{status:X8}", vendor));
                        continue;
                    }

                    var data =
                        Marshal.PtrToStructure<PerformanceData>(
                            perf);

                    double temperature =
                        data.Temperature / 10.0;

                    double? temp =
                        temperature > 0 && temperature <= 150
                            ? temperature : null;

                    float? rpm =
                        data.FanRPM > 0 && data.FanRPM <= 20000
                            ? (float)data.FanRPM : null;

                    result.Add((
                        name, temp, rpm,
                        $"Temperature raw={data.Temperature}, " +
                        $"fan raw={data.FanRPM}, vendor=0x{vendor:X4}",
                        vendor));
                }
                finally
                {
                    Marshal.FreeHGlobal(perf);
                }
            }
        }
        catch (Exception ex)
        {
            result.Add((
                "WDDM", null, null,
                ex.GetType().Name, 0));
        }
        finally
        {
            foreach (uint value in handles)
            {
                uint handle = value;
                D3DKMTCloseAdapter(ref handle);
            }

            if (buffer != IntPtr.Zero)
                Marshal.FreeHGlobal(buffer);
        }

        return result;
    }
}
