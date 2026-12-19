// SPDX-License-Identifier: GPL-3.0-or-later
// Private Windows child of hote-local.cjs. No scripts or interactive console.
using System;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Threading;
[assembly: System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.8")]

internal static class SessionDuo
{
    private static string Read(string name)
    {
        return Environment.GetEnvironmentVariable(name) ?? "";
    }

    private static bool Same(string a, string b)
    {
        return String.Equals(a, b, StringComparison.OrdinalIgnoreCase);
    }

    private static bool LocalFileName(string path, string name)
    {
        return path.Length > 3 && path[1] == ':' && path[2] == '\\'
            && path.IndexOfAny(Path.GetInvalidPathChars()) < 0
            && path.IndexOf(':', 2) < 0 && Same(Path.GetFullPath(path), path)
            && Same(Path.GetFileName(path), name);
    }

    private static ProcessStartInfo Prepare(string serie)
    {
        if (serie != "X" && serie != "S") return null;
        string console = serie == "S" ? "series-s" : "series-x";
        string exe = Read("C22_RUN_EXE"), title = Read("C22_RUN_TITLE");
        string dir = Read("C22_DUO_DIR"), slot = Read("C22_DUO_LOCAL");
        ulong instance;
        if (!UInt64.TryParse(Read("C22_DUO_INSTANCE"), NumberStyles.None,
                            CultureInfo.InvariantCulture, out instance) || instance == 0
            || (slot != "0" && slot != "1")
            || !Same(dir, Environment.CurrentDirectory)
            || !Same(Read("LARP_DATA_DIR"), Path.Combine(dir, "data"))
            || !Same(Read("LARP_CACHE_DIR"), Path.Combine(dir, "cache"))
            || !Same(Read("VICTORY_SCRIPTHOOK_DIR"), Path.Combine(dir, "runtime"))
            || !LocalFileName(exe, "larp-coop.exe")
            || !LocalFileName(title, "game_scarlett_master.exe")) return null;

        var start = new ProcessStartInfo();
        start.FileName = exe;
        start.WorkingDirectory = dir;
        start.Arguments = "run \"" + title + "\" --execute --console " + console + " -- -skipToIIS";
        start.UseShellExecute = false;
        start.CreateNoWindow = true;
        start.EnvironmentVariables.Remove("C22_RUN_TITLE");
        start.EnvironmentVariables.Remove("C22_RUN_EXE");
        return start;
    }

    private static bool Busy()
    {
        bool running = false;
        foreach (Process proc in Process.GetProcesses())
        {
            using (proc)
            {
                string name;
                try { name = proc.ProcessName; }
                catch (InvalidOperationException) { continue; } // Already exited.
                if (name.StartsWith("vodka", StringComparison.OrdinalIgnoreCase)
                    || name.StartsWith("larp", StringComparison.OrdinalIgnoreCase)
                    || name.StartsWith("game_scarlett", StringComparison.OrdinalIgnoreCase))
                    running = true;
            }
        }
        return running;
    }

    private static int Main(string[] args)
    {
        try
        {
            if (args.Length != 1) return 42;
            ProcessStartInfo start = Prepare(args[0]);
            if (start == null) return 42;
            bool created;
            using (var guard = new Mutex(true, "HNH-GPT-session", out created))
            {
                if (!created) return 41;
                try
                {
                    if (Busy()) return 41;
                    using (var app = Process.Start(start))
                    {
                        if (app == null) return 43;
                        app.WaitForExit();
                        return app.ExitCode;
                    }
                }
                finally { guard.ReleaseMutex(); }
            }
        }
        catch { return 43; } // Do not leak paths or environment in a popup.
    }
}
