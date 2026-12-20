// SPDX-License-Identifier: GPL-3.0-or-later
// Solo 1.9.42 only. Mirrors hote-local.cjs, including the fixed six-module preset.
using System;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;

namespace Hnh {
    internal static class PlanCommun {
        const string Signature = "72433a6b2dcf80448d0bfc53dfd3621977b9dbd8c8ab8e7f3bf50df5c1d74e57";
        const ulong MiB = 1UL << 20;

        [StructLayout(LayoutKind.Sequential)]
        struct Memoire {
            internal uint Taille, Charge;
            internal ulong Total, Libre, TotalPage, LibrePage, TotalVirtuel, LibreVirtuel, Etendu;
        }
        [DllImport("kernel32.dll")]
        static extern bool GlobalMemoryStatusEx(ref Memoire m);
        [DllImport("kernel32.dll")]
        static extern bool GetProcessAffinityMask(IntPtr process, out UIntPtr mask, out UIntPtr systemMask);

        static int Fils() {
            UIntPtr mask, system;
            if(GetProcessAffinityMask(new IntPtr(-1), out mask, out system)) {
                int count = 0;
                for(ulong n = mask.ToUInt64(); n != 0; n &= n - 1) count++;
                if(count != 0) return count;
            }
            return Math.Max(1, Environment.ProcessorCount);
        }

        // Wire order is logical / physical / performance / RAM / free / VRAM /
        // budget / usage. The last field belongs to the probe, never the game.
        static int[] Lire(string text) {
            if(text == null || text.Length > 90) return null;
            string[] parts = text.Split('-');
            if(parts.Length != 9 || parts[0] != "36") return null;
            var n = new int[8];
            for(int i = 0; i < n.Length; ++i) {
                string s = parts[i + 1];
                if(s.Length < 1 || s.Length > 8) return null;
                foreach(char ch in s) {
                    if(ch < '0' || ch > '9') return null;
                    n[i] = n[i] * 10 + (ch - '0');
                }
            }
            if(n[0] > 64 || n[1] > n[0] || n[2] > n[1] ||
               ((n[0] == 0) != (n[1] == 0)) || ((n[1] == 0) != (n[2] == 0)) ||
               n[3] < 1024 || n[3] > 16777216 || n[4] > n[3] ||
               n[5] > 1048576 || n[6] > 1048576 || (n[5] == 0 && n[6] != 0)) return null;
            n[6] = Math.Min(n[5], n[6]);
            n[7] = 0;
            return n;
        }

        static int[] Sonder(string outil) {
            if(String.IsNullOrEmpty(outil) || outil.Length < 4 || outil[1] != ':' ||
               outil[2] != '\\' || outil.IndexOf(':', 2) >= 0) return null;
            try {
                string exe = Path.GetFullPath(outil);
                if(!String.Equals(exe, outil, StringComparison.OrdinalIgnoreCase) ||
                   !String.Equals(Path.GetFileName(exe), "HNH-Config.exe", StringComparison.OrdinalIgnoreCase)) return null;
                string dir = Path.GetDirectoryName(exe);
                if(new DriveInfo(Path.GetPathRoot(exe)).DriveType != DriveType.Fixed) return null;
                for(string p = exe; !String.IsNullOrEmpty(p); p = Path.GetDirectoryName(p))
                    if((File.GetAttributes(p) & FileAttributes.ReparsePoint) != 0) return null;
                foreach(string item in Directory.EnumerateFileSystemEntries(dir))
                    if(item.EndsWith(".dll", StringComparison.OrdinalIgnoreCase)) return null;
                // Keep the verified image open against replacement throughout launch.
                using(var file = new FileStream(exe, FileMode.Open, FileAccess.Read, FileShare.Read))
                using(var sha = SHA256.Create()) {
                    if(file.Length == 0 || file.Length > 1024 * 1024 ||
                       !String.Equals(BitConverter.ToString(sha.ComputeHash(file)).Replace("-", ""),
                                      Signature, StringComparison.OrdinalIgnoreCase)) return null;
                    var info = new ProcessStartInfo(exe, "--scan") {
                        WorkingDirectory = dir, UseShellExecute = false, CreateNoWindow = true,
                        WindowStyle = ProcessWindowStyle.Hidden, RedirectStandardOutput = true, RedirectStandardError = true
                    };
                    info.EnvironmentVariables.Clear();
                    info.EnvironmentVariables["SystemRoot"] = Path.GetDirectoryName(Environment.SystemDirectory);
                    info.EnvironmentVariables["PATH"] = Environment.SystemDirectory;
                    using(var proc = Process.Start(info)) {
                        if(proc == null) return null;
                        if(!proc.WaitForExit(2500)) {
                            try { proc.Kill(); } catch(InvalidOperationException) {}
                            return null;
                        }
                        if(proc.ExitCode != 0) return null;
                        var buf = new char[513];
                        int read = proc.StandardOutput.ReadBlock(buf, 0, buf.Length);
                        if(read > 512 || proc.StandardError.ReadBlock(new char[513], 0, 513) > 512) return null;
                        return Lire(new string(buf, 0, read).Trim());
                    }
                }
            } catch(Exception e) when (e is IOException || e is UnauthorizedAccessException ||
                e is System.Security.SecurityException || e is ArgumentException || e is InvalidOperationException ||
                e is NotSupportedException || e is CryptographicException || e is System.ComponentModel.Win32Exception) {
                return null;
            }
        }

        internal static void Appliquer(ProcessStartInfo cmd, bool small, string mode, string outil) {
            if(cmd == null) throw new ArgumentNullException("cmd");
            var probe = mode == "auto" || mode == "latency" ? Sonder(outil) : null;
            var m = new Memoire { Taille = (uint)Marshal.SizeOf(typeof(Memoire)) };
            if(!GlobalMemoryStatusEx(ref m) || m.Total < 1024 * MiB || m.Libre > m.Total) {
                if(probe != null) {
                    m.Total = (ulong)probe[3] * MiB;
                    m.Libre = (ulong)probe[4] * MiB;
                } else {
                    m.Total = m.Libre = 0;
                    mode = "fixed";
                }
            }
            Configurer(cmd, small, mode, Fils(), m.Total, m.Libre, probe);
        }

        static string Nombre(int n) { return n.ToString(CultureInfo.InvariantCulture); }

        static void Configurer(ProcessStartInfo cmd, bool small, string mode, int l,
                               ulong total, ulong available, int[] probe) {
            var e = cmd.EnvironmentVariables;
            bool latency = mode == "latency";
            bool adaptive = latency || mode == "auto";
            int group = Math.Max(2, Math.Min(8, l / 2));
            bool reduced = total <= 20480 * MiB || available < 6144 * MiB;
            // Do not touch the user's display, API, reconstruction, frame generation,
            // input, timing, profile or file paths. The old engines never call this.
            foreach(string k in new[] {
                "LARP_OPT_RELEASE_HELD","LARP_OPT_VIEW_MIRROR","LARP_HEAP_DIRECT","LARP_OBJECT_DIRECT",
                "LARP_SUBMIT_AHEAD","LARP_HNH_ENVOI_COUPE","LARP_HNH_DIRECT_PRESENT",
                "LARP_BG_ECORES","LARP_ASYNC_COMPUTE","LARP_HNH_THIN_ACTIVE","LARP_HNH_FENETRE",
                "LARP_HNH_PREP_INDEX","LARP_HNH_FLIGHT_INDEX","LARP_HNH_RAM_TAS","LARP_HNH_FILES_RAM",
                "LARP_HNH_RESERVE_RAM","LARP_HNH_RAM_URGENCE","LARP_HNH_UNE_COPIE","HNH_GPT_EXP_WATCH_REUSE",
                "HNH_GPT_EXP_PLAN_REUSE","HNH_GPT_EXP_THIN_REFS","HNH_GPT_EXP_WINDOW","HNH_GPT_193_FIFO",
                "HNH_GPT_193_HOST","HNH_GPT_193_PIPE","HNH_GPT_193_THIN","HNH_GPT_194_OWNERS",
                "HNH_GPT_195_WIDE","HNH_GPT_195_COLD_UPLOAD","HNH_GPT_C21_SCHEMA","LARP_HNH_C25_UPLOADS",
                "LARP_HNH_C29_FLOW","HNH_GPT_1930_RC2_EXTERNAL","LARP_DEFER_LISTS","LARP_HNH_C31_PSO",
                "LARP_HNH_C31_FINISH","LARP_HNH_C31_RAM","LARP_HNH_C31_VRAM","HNH_GPT_1931_CONSTANTS",
                "HNH_GPT_1931_PARALLEL_READ","LARP_HNH_C32_PC","LARP_HNH_C32_SCHED","LARP_HNH_C34_AUTO",
                "LARP_HNH_C34_DEMAND","LARP_HNH_C34_INDEX","LARP_HNH_C33_PREP","LARP_HNH_C33_STREAM",
                "LARP_HNH_C33_RAM","LARP_HNH_C35_CPU","LARP_HNH_C35_GPU","LARP_HNH_C35_IO",
                "LARP_HNH_C35_PSO","LARP_HNH_C35_RANGES","LARP_HNH_C35_DRAW"
            }) e[k] = "1";
            foreach(string k in new[] {
                "LARP_LAZY_PIPELINES","LARP_THIN_LARGEST_FIRST","LARP_HEAP_SCATTER","LARP_THIN_TRACE_MS",
                "LARP_HNH_C32_PIPE","LARP_HNH_C32_VRAM","LARP_HNH_C32_UPLOAD","LARP_HNH_C32_BIND",
                "LARP_HNH_C32_LISTS","LARP_HNH_C32_IO","LARP_HNH_C33_EARLY_CAP"
            }) e[k] = "0";
            // Clear stale adaptive keys when the same command is reused for fixed.
            foreach(string k in new[] {
                "LARP_HNH_MIPS","LARP_HNH_C21_MIP_READ","LARP_PIPELINE_RECOVERY","LARP_ASYNC_RESIDENT",
                "LARP_UPLOAD_ARENA_SHARED","LARP_UPLOAD_ARENA_AHEAD","LARP_UPLOAD_HEAP_RETAIN","LARP_HEAP_GROW_ONE",
                "LARP_PIPELINE_WORKERS","LARP_PRELOAD_THREADS","LARP_PRELOAD_CPU"
            }) e.Remove(k);
            e["LARP_HNH_DEUX_ETAGES"] = adaptive ? "reste" : "1";
            e["LARP_PRELOAD_NO_DEPTH"] = "drawn";
            e["LARP_HNH_FEED_REVEIL"] = "hybride";
            e["LARP_HNH_RAM_ZLIB"] = "eco";
            e["LARP_HNH_VRAM"] = "auto";
            e["LARP_HNH_UNE_COPIE_MB"] = "512";
            e["HNH_GPT_1925_MEMORY"] = "both";
            e["LARP_HNH_C21_RESIDENCE"] = "fifo";
            e["HNH_GPT_1927_EXPERIMENT"] = "pc-flow";
            e["LARP_HNH_C26_SUBMIT"] = "cpu";
            e["LARP_SUBRENDER_WORKERS"] = Nombre(Math.Max(5, group));
            e["LARP_THIN_THREADS"] = Nombre(group);
            e["LARP_IN_WORLD_PIPELINE_WORKERS"] = Nombre(reduced ? 2 : Math.Max(2, group / 2));
            e["LARP_ARENA_KEEP"] = reduced ? "64" : small && total > 40960 * MiB && available >= 16384 * MiB ? "192" : "128";
            if(total >= 24576 * MiB && available >= 6144 * MiB) e["LARP_HNH_MIPS"] = "reserve";
            if(!adaptive) return;

            bool same = probe != null && probe[0] > 0 && probe[0] == l;
            int p = same ? probe[1] : 0, fast = same ? probe[2] : 0;
            int gpu = probe == null ? 0 : probe[5], budget = probe == null ? 0 : probe[6];
            int ram = (int)(total / MiB), free = (int)(available / MiB);
            bool known = ram > 0 && free > 0 && free <= ram;
            bool constrained = p > 0 && p < 6;
            bool fewFast = fast > 0 && fast < 6 && fast < p;
            bool tight = (ram > 0 && ram <= 20480) || (free > 0 && free < 6144);
            int translate = p > 0 ? Math.Min(group, Math.Max(2, p)) : group;
            if(fast > 0 && fast < p && fast < translate)
                translate = Math.Min(translate, Math.Max(2, fast + (p - fast) / (latency ? 4 : 2)));
            int background = l < 6 || (p > 0 && p < 3) ? 1 :
                !known || tight || constrained || l < 12 ? 2 : l < 16 || fewFast || latency ? 3 : 4;
            e["LARP_THIN_THREADS"] = Nombre(translate);
            e["LARP_IN_WORLD_PIPELINE_WORKERS"] = Nombre(background);
            e["LARP_HNH_C34_DEMAND"] = known && ram >= 30720 && free >= 6144 && l >= 16 &&
                background >= 3 && !fewFast ? "1" : "0";
            e["LARP_PIPELINE_RECOVERY"] = !latency && known && ram >= 30720 && free >= 8192 &&
                l >= 12 && !constrained && !fewFast ? "1" : "0";
            bool fewWorkers = latency && fast > 0 && l <= 12 && p - fast < 4;
            if(known && (tight || fewWorkers)) e["LARP_HNH_C21_MIP_READ"] = "direct";

            // The scanner cannot measure the game's live local residency.
            bool low = budget > 0 ? budget < 8192 : gpu > 0 && gpu < 8192;
            bool critical = free > 0 && free < 3072;
            bool warm = ram >= 30720 && free >= 12288 && (latency || (small && ram > 40960 && free >= 16384));
            e["LARP_HNH_VRAM"] = low ? "eco" : "auto";
            if(!(ram >= 24576 && free >= 6144 && (gpu == 0 || gpu >= 12288) && (budget == 0 || budget >= 12288)))
                e["LARP_HNH_MIPS"] = "reemploi";
            e["LARP_ARENA_KEEP"] = critical ? "32" : tight ? "64" : warm ? "192" : "128";
            e["LARP_HNH_UNE_COPIE_MB"] = low ? "256" : "512";
            e["LARP_ASYNC_RESIDENT"] = "1";
            e["LARP_UPLOAD_ARENA_SHARED"] = "1";
            e["LARP_UPLOAD_ARENA_AHEAD"] = critical ? "0" : "1";
            e["LARP_UPLOAD_HEAP_RETAIN"] = "1";
            e["LARP_HEAP_GROW_ONE"] = "1";
        }
    }
}
