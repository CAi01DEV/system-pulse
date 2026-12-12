using System.Diagnostics;
using System.Globalization;

internal static class AdlxSensors
{
    internal record Reading(
        string Name, double? Temperature, float? Rpm);

    private static Task<List<Reading>>? pending;
    private static List<Reading> cache = new();
    private static DateTime requested;
    private static DateTime completed;

    public static string Status { get; private set; } =
        "Not initialized";

    private static List<Reading> Read()
    {
        var result = new List<Reading>();

        try
        {
            var path = Path.Combine(
                AppContext.BaseDirectory, "pulse-adlx.exe");

            if (!File.Exists(path))
            {
                Status = "Provider missing";
                return result;
            }

            using var process = Process.Start(
                new ProcessStartInfo(path)
                {
                    UseShellExecute = false,
                    CreateNoWindow = true,
                    RedirectStandardOutput = true,
                    RedirectStandardError = true
                });

            if (process == null)
                return result;

            var stdout = process.StandardOutput.ReadToEndAsync();
            var stderr = process.StandardError.ReadToEndAsync();

            if (!process.WaitForExit(4000))
            {
                process.Kill(true);
                Status = "Provider timeout";
                return result;
            }

            if (process.ExitCode != 0)
            {
                Status = "Provider exited with error";
                return result;
            }

            foreach (var line in stdout.GetAwaiter()
                .GetResult().Split('\n'))
            {
                var fields = line.TrimEnd('\r').Split('\t');

                if (fields.Length != 4 || fields[0] != "GPU")
                    continue;

                double? temperature = null;
                float? rpm = null;

                if (double.TryParse(fields[2],
                    NumberStyles.Float,
                    CultureInfo.InvariantCulture, out var t)
                    && double.IsFinite(t)
                    && t > 0 && t <= 150)
                    temperature = t;

                if (float.TryParse(fields[3],
                    NumberStyles.Float,
                    CultureInfo.InvariantCulture, out var r)
                    && float.IsFinite(r)
                    && r >= 0 && r <= 20000)
                    rpm = r;

                result.Add(new Reading(
                    fields[1], temperature, rpm));
            }

            Status = result.Count == 0
                ? "No AMD adapters or runtime unavailable"
                : $"{result.Count} AMD adapter(s)";
        }
        catch (Exception ex)
        {
            Status = ex.GetType().Name;
        }

        return result;
    }

    public static List<Reading> Get()
    {
        var now = DateTime.UtcNow;

        if (pending?.IsCompleted == true)
        {
            cache = pending.IsCompletedSuccessfully
                ? pending.Result : new();

            completed = now;
            pending = null;
        }

        if (pending == null &&
            (now - requested).TotalSeconds >= 10)
        {
            requested = now;
            pending = Task.Run(Read);
        }

        return (now - completed).TotalSeconds <= 20
            ? cache : new();
    }
}
