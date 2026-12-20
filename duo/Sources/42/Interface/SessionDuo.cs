// SPDX-License-Identifier: GPL-3.0-or-later
// Private Windows child of hote-local.cjs. No scripts or interactive console.
using System;
using System.Collections.Concurrent;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Text;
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
    // The engine reports CPU time spent waiting for graphics work, not GPU
    // execution time. copy_us is already part of prep_us. Memory is in bytes.
    // -1 means unavailable throughout (in particular, a missing DXGI sample
    // must not be interpreted as zero bytes of video memory in use).
    private sealed class PcReport
    {
        private const string Header =
            "window,segment,window_first,interval_count,window_frames,window_draws,window_prep_us,window_dropped,window_extra,"+
            "elapsed_us,image_w,image_h,output_w,output_h,gpu_wait_us,copy_us,copy_bytes,back_us,back_bytes,"+
            "dxgi_age_us,local_budget_bytes,local_used_bytes,shared_budget_bytes,shared_used_bytes,"+
            "c34_builds,c34_hits,c34_spans,process_lag_us,working_set_bytes,private_bytes,cpu_total_us,cpu_delta_us,sample_delta_us";
        private readonly BlockingCollection<long[]> queue = new BlockingCollection<long[]>(4);
        private readonly Stopwatch clock = Stopwatch.StartNew();
        private readonly Thread worker;
        private readonly Process app;
        private readonly string dir;
        private long[] pending;
        private long sequence;
        private long[] pc, index;

        private PcReport(Process app, string dir)
        {
            this.app=app;this.dir=dir;
            worker=new Thread(Write){IsBackground=true,Name="HNH PC telemetry"};
            worker.Start();
        }

        internal static PcReport Start(Process app,string dir)
        {
            try{return new PcReport(app,dir);}
            catch(SystemException){return null;}
        }

        private static long Field(string line,string key)
        {
            string tag=" "+key+"=";
            int i=line.IndexOf(tag,StringComparison.Ordinal);
            if(i<0)return -1;
            i+=tag.Length;int j=i;
            while(j<line.Length&&line[j]>='0'&&line[j]<='9')j++;
            long value;
            return (j==line.Length||Char.IsWhiteSpace(line[j]))
                &&long.TryParse(line.Substring(i,j-i),NumberStyles.None,CultureInfo.InvariantCulture,out value)
                ?value:-1;
        }

        internal void Index(string line)
        {
            index=new[]{Field(line,"builds"),Field(line,"hits"),Field(line,"spans")};
        }
        internal void Picture(string line)
        {
            long age=Field(line,"dxgi_age_us");
            pc=new[]{Field(line,"frames"),Field(line,"elapsed_us"),Field(line,"image_w"),Field(line,"image_h"),
                Field(line,"output_w"),Field(line,"output_h"),Field(line,"gpu_wait_us"),Field(line,"copy_us"),
                Field(line,"copy_bytes"),Field(line,"back_us"),Field(line,"back_bytes"),age,
                age<0?-1:Field(line,"local_budget"),age<0?-1:Field(line,"local_used"),
                age<0?-1:Field(line,"shared_budget"),age<0?-1:Field(line,"shared_used")};
        }
        internal void Window(long frames,long draws,long prep,long dropped)
        {
            // A window can lack intervals (first frame or diagnostics disabled).
            // Never marry its counters to the next sequence.
            Submit(-1,-1,-1,-1);
            if(frames>0){
                pending=new long[33];
                for(int i=0;i<pending.Length;i++)pending[i]=-1;
                pending[0]=++sequence;
                pending[4]=frames;pending[5]=draws;pending[6]=prep;pending[7]=dropped;
                if(pc!=null&&pc[0]==frames)Array.Copy(pc,1,pending,9,15);
                if(index!=null)Array.Copy(index,0,pending,24,3);
                pending[27]=clock.Elapsed.Ticks/10;
            }
            pc=null;index=null;
        }
        internal void Submit(long segment,long first,long n,long extra)
        {
            if(pending==null)return;
            pending[1]=segment;pending[2]=first;pending[3]=n;pending[8]=extra;
            // Drop this sample rather than stalling stderr on a slow disk.
            queue.TryAdd(pending);
            pending=null;
        }
        internal void Finish()
        {
            Submit(-1,-1,-1,-1);
            queue.CompleteAdding();
            worker.Join(750); // Only after the engine has closed its stderr.
        }
        private void Write()
        {
            try{
                using(var file=new FileStream(Path.Combine(dir,"pc.csv"),FileMode.CreateNew,FileAccess.Write,FileShare.Read))
                using(var writer=new StreamWriter(file,new UTF8Encoding(false))){
                    writer.WriteLine(Header);
                    long previous=-1,previousCpu=-1;
                    foreach(long[] row in queue.GetConsumingEnumerable()){
                        long now=clock.Elapsed.Ticks/10;
                        row[27]=now-row[27];
                        // Delayed data (e.g. missing interval log) cannot be
                        // attributed to the old window. Retain the engine data.
                        if(app!=null&&row[27]<=1000000){
                            try{
                                app.Refresh();
                                row[28]=app.WorkingSet64;
                                row[29]=app.PrivateMemorySize64;
                                row[30]=app.TotalProcessorTime.Ticks/10;
                            }catch(SystemException){} // Process exited or denied.
                        }
                        if(previousCpu>=0&&row[30]>=previousCpu&&now>previous){
                            row[31]=row[30]-previousCpu;row[32]=now-previous;
                        }
                        previousCpu=row[30];previous=now;
                        var line=new StringBuilder();
                        foreach(long value in row){
                            if(line.Length!=0)line.Append(',');
                            line.Append(value.ToString(CultureInfo.InvariantCulture));
                        }
                        writer.WriteLine(line);writer.Flush();
                    }
                }
            }catch(SystemException){} // Optional file, never interrupt play.
        }
    }

    // Only the CSV worker touches the disk in the C35 CPU mode. One queue
    // element is a full verified sample window. Never block the engine's
    // stderr for a busy volume. No strings from the title are queued.
    private sealed class Intervals {
        private readonly BlockingCollection<StringBuilder> queue;
        private readonly Thread writer;
        private StreamWriter file;
        private readonly string dir;
        private long lost;
        private volatile bool failed;
        internal Intervals(string directory,bool background) {
            dir=directory;
            if(background) {
                try{
                    queue=new BlockingCollection<StringBuilder>(8);
                    writer=new Thread(Drain){IsBackground=true,Priority=ThreadPriority.BelowNormal,Name="HNH images"};
                    writer.Start();
                    return;
                }catch(SystemException){queue=null;writer=null;}
            }
            Open();
        }
        private void Open(){
            try {
                file=new StreamWriter(new FileStream(Path.Combine(dir,"images.csv"),FileMode.CreateNew,FileAccess.Write,FileShare.Read),new UTF8Encoding(false));
                file.WriteLine("segment,frame,interval_us,window_first,window_frames,window_draws,window_prep_us,window_dropped,window_extra");
            } catch(SystemException){failed=true;Close();}
        }
        private void Close(){
            if(file!=null)try{file.Dispose();}catch(SystemException){failed=true;}finally{file=null;}
        }
        private void Write(StringBuilder data){
            if(file==null){Interlocked.Increment(ref lost);return;}
            try{file.Write(data);file.Flush();}
            catch(SystemException){failed=true;Interlocked.Increment(ref lost);Close();}
        }
        private void Drain(){
            Open();
            try{foreach(var window in queue.GetConsumingEnumerable())Write(window);}
            catch(SystemException){failed=true;}
            finally{Close();}
        }
        internal void Push(StringBuilder data){
            if(queue==null)Write(data);
            else if(!queue.TryAdd(data))Interlocked.Increment(ref lost);
        }
        internal void Finish(){
            if(queue==null)Close();
            else{
                queue.CompleteAdding();
                if(!writer.Join(1200))failed=true;
            }
        }
        internal long Lost { get{return Interlocked.Read(ref lost);} }
        internal bool Error { get{return failed;} }
        internal int Buffered {get{return queue==null?0:1;}}
    }
    private sealed class PcActivity {
        private long io,cpu,starter=-1,full=-1,tails=-1,tailBytes=-1,pso=-1,locks=-1,saved=-1,submit=-1;
        internal void Observe(string line){
            if(line.Contains("hnh c35 io reader leases enabled"))io=1;
            if(line.Contains("hnh c35 cpu single-writer"))cpu=1;
            if(line.Contains("hnh c35 gpu cumulative")){
                starter=Number(line,"starter=");full=Number(line,"full=");
                tails=Number(line,"tails=");tailBytes=Number(line,"tail_bytes=");
            }
            if(line.Contains("hnh c35 pso startup")){
                pso=Number(line,"candidates=");locks=Number(line,"locks=");
                saved=Number(line,"grouped_savings=");submit=Number(line,"submit_us=");
            }
        }
        internal void Finish(string dir,Intervals report){
            try{
                using(var output=new StreamWriter(new FileStream(Path.Combine(dir,"activite-c35.csv"),FileMode.CreateNew,FileAccess.Write,FileShare.Read),new UTF8Encoding(false))){
                    output.WriteLine("buffered,windows_lost,writer_error,io_seen,cpu_seen,small_blocks,full_blocks,tail_reuse,tail_bytes,pso_candidates,pso_locks,pso_grouped_savings,pso_submit_us");
                    output.WriteLine(String.Join(",",new long[]{report.Buffered,report.Lost,report.Error?1:0,io,cpu,starter,full,tails,tailBytes,pso,locks,saved,submit}));
                }
            }catch(SystemException){}
        }
    }

    private static void Observe(StreamReader source,string dir,Process app)
    {
        var report=new Intervals(dir,Read("LARP_HNH_C35_CPU")=="1");
        var activity=new PcActivity();
        PcReport pc=PcReport.Start(app,dir);
        try{
            long segment=0,count=0,draws=0,prep=0,dropped=0;
            string line;
            while((line=source.ReadLine())!=null){
                if(line.Contains("hnh c35 "))activity.Observe(line);
                if(line.Contains("hnh c34 index builds=")){pc?.Index(line);continue;}
                if(line.Contains("hnh pc frames=")){pc?.Picture(line);continue;}
                if(line.Contains("hnh window frames=")){
                    count=Number(line,"frames=");draws=Number(line,"draws=");prep=Number(line,"prep_us=");dropped=Number(line,"dropped=");
                    pc?.Window(count,draws,prep,dropped);
                    continue;
                }
                if(count<=0||count>4096||!line.Contains("hnh gpt191 intervals first="))continue;
                long observed=count,n=Number(line,"count=");count=0;
                long first=Number(line,"first="),extra=Number(line,"extra=");
                int at=line.IndexOf(" us=",StringComparison.Ordinal);
                if(n<=0||(n!=observed&&!(first==0&&observed==n+1))||at<0||first<0||extra<0||draws<0||prep<0||dropped<0)continue;
                string[] values=line.Substring(at+4).Split(',');
                if(values.Length!=n)continue;
                if(first>long.MaxValue-n)continue;
                var data=new System.Text.StringBuilder();
                long nextSegment=first==0?segment+1:segment;
                for(int i=0;i<values.Length;i++){
                    uint micros;
                    if(!uint.TryParse(values[i],NumberStyles.None,CultureInfo.InvariantCulture,out micros)){data.Clear();break;}
                    data.Append(nextSegment).Append(',').Append(first+i).Append(',').Append(micros).Append(',').Append(first).Append(',').Append(n).Append(',').Append(draws).Append(',').Append(prep).Append(',').Append(dropped).Append(',').Append(extra).AppendLine();
                }
                if(data.Length==0)continue;
                segment=nextSegment;
                pc?.Submit(segment,first,n,extra);
                report.Push(data);
            }
        }finally{
            pc?.Finish();
            report.Finish();
            activity.Finish(dir,report);
        }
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
                        // An invitation, an admission and a successful Process.Start are distinct states.
                        try {
                            using (var marker = new FileStream(Path.Combine(start.WorkingDirectory,"moteur-pret"),
                                    FileMode.CreateNew, FileAccess.Write, FileShare.None)) marker.WriteByte(1);
                        } catch (IOException) { } catch (UnauthorizedAccessException) { }
                        // Consume only numeric telemetry. Never persist full title logs.
                        Observe(app.StandardError, start.WorkingDirectory, app);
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
