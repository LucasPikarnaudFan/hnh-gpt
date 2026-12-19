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
            || !Same(Read("C22_DUO_SERIE"), serie)
            || !Same(Read("LARP_CACHE_DIR"), Path.Combine(Path.GetDirectoryName(dir), "cache-"+serie))
            || !Same(exe,Path.GetFullPath(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"..","..","Moteur-HNH","vodka.exe")))
            || !Same(Path.GetDirectoryName(dir),Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"sessions"))
            || !Same(Read("VICTORY_SCRIPTHOOK_DIR"), Path.Combine(dir, "runtime"))
            || !LocalFileName(exe, "vodka.exe")
            || !LocalFileName(title, "game_scarlett_master.exe")) return null;

        var start = new ProcessStartInfo();
        start.FileName = exe;
        start.WorkingDirectory = dir;
        start.Arguments = "run \"" + title + "\" --execute --console " + console + " -- -skipToIIS";
        start.UseShellExecute = false;
        start.CreateNoWindow = true;
        start.RedirectStandardError = true;
        start.EnvironmentVariables.Remove("C22_RUN_TITLE");
        start.EnvironmentVariables.Remove("C22_RUN_EXE");
        return start;
    }

    private static long Number(string s,string tag)
    {
        int i=s.IndexOf(tag,StringComparison.Ordinal);
        if(i<0)return -1;
        i+=tag.Length;int j=i;
        while(j<s.Length&&s[j]>='0'&&s[j]<='9')j++;
        long x;
        return long.TryParse(s.Substring(i,j-i),NumberStyles.None,CultureInfo.InvariantCulture,out x)?x:-1;
    }
    private static void Observe(StreamReader source,string dir)
    {
        StreamWriter report=null;
        try{
            try{
                report=new StreamWriter(new FileStream(Path.Combine(dir,"images.csv"),FileMode.CreateNew,FileAccess.Write,FileShare.Read));
                report.WriteLine("segment,frame,interval_us,window_first,window_frames,window_draws,window_prep_us,window_dropped,window_extra");
            }catch(IOException){}catch(UnauthorizedAccessException){}
            long segment=0,count=0,draws=0,prep=0,dropped=0;
            string line;
            while((line=source.ReadLine())!=null){
                if(report==null)continue;
                if(line.Contains("hnh window frames=")){
                    count=Number(line,"frames=");draws=Number(line,"draws=");prep=Number(line,"prep_us=");dropped=Number(line,"dropped=");
                    continue;
                }
                if(count<=0||count>4096||!line.Contains("hnh gpt191 intervals first="))continue;
                long observed=count,n=Number(line,"count=");count=0;
                long first=Number(line,"first="),extra=Number(line,"extra=");
                int at=line.IndexOf(" us=",StringComparison.Ordinal);
                if(n<=0||(n!=observed&&!(first==0&&observed==n+1))||at<0||first<0||extra<0||draws<0||prep<0||dropped<0)continue;
                string[] values=line.Substring(at+4).Split(',');
                if(values.Length!=n)continue;
                if(first==0)segment++;var data=new System.Text.StringBuilder();
                for(int i=0;i<values.Length;i++){
                    uint micros;
                    if(!uint.TryParse(values[i],NumberStyles.None,CultureInfo.InvariantCulture,out micros)){data.Clear();break;}
                    data.Append(segment).Append(',').Append(first+i).Append(',').Append(micros).Append(',').Append(first).Append(',').Append(n).Append(',').Append(draws).Append(',').Append(prep).Append(',').Append(dropped).Append(',').Append(extra).AppendLine();
                }
                try{report.Write(data);report.Flush();}
                catch(IOException){try{report.Dispose();}catch(IOException){}report=null;}
            }
        }finally{if(report!=null)try{report.Dispose();}catch(IOException){}}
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
                        // Consume only numeric telemetry. Never persist full title logs.
                        Observe(app.StandardError, start.WorkingDirectory);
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
