using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.Threading;

namespace Hnh
{
    // Un exemplaire par processus. Relever() suit la cadence de GptSession (2 s).
    // session.ini, en Mio, sur la durée du processus, chargement compris :
    //   gpu_dedicated_max, gpu_shared_max : pics séparés des compteurs Windows
    //   du PID, sommés sur les adaptateurs à chaque instant. Ne pas additionner
    //   les deux pics, ni les confondre avec les allocations internes du moteur.
    //   ram_available_min, ram_available_max : RAM physique disponible du PC.
    //   gpu_samples, ram_samples : nombres de mesures valides, indépendants.
    // Une série absente ne produit aucune ligne, même pour son nombre de mesures.
    internal sealed class SuiviGpt : IDisposable
    {
        readonly List<string> gpuRows=new List<string>{"heure;dediee_mo;partagee_mo"};
        readonly object sync = new object();
        readonly string prefix;
        readonly WaitCallback collect;
        PerformanceCounterCategory category;
        volatile bool closed;
        int busy;
        int retry;
        int gpuSamples, ramSamples;
        long dedicatedMax, sharedMax, availableMin = long.MaxValue, availableMax;

        public SuiviGpt(int pid)
        {
            prefix = pid > 0 ? "pid_" + pid.ToString(CultureInfo.InvariantCulture) + "_" : null;
            collect = ReadGpu;
        }

        public void Relever()
        {
            if (closed) return;
            // Même mesure physique que dans le diagnostic. Ne dépend pas du
            // libellé localisé de la catégorie Memory ni du fournisseur GPU.
            try
            {
                var ram = new Natif.MEMORYSTATUSEX();
                if (Natif.GlobalMemoryStatusEx(ram) && ram.ullTotalPhys != 0 && ram.ullAvailPhys <= ram.ullTotalPhys)
                {
                    long bytes = checked((long)ram.ullAvailPhys);
                    lock (sync)
                    {
                        if (closed) return;
                        availableMin = Math.Min(availableMin, bytes);
                        availableMax = Math.Max(availableMax, bytes);
                        ++ramSamples;
                    }
                }
            }
            catch { }

            // La première ouverture des compteurs peut être lente. Aucun relevé
            // en file si le précédent est encore actif, aucune attente à la sortie.
            if (prefix == null || Interlocked.CompareExchange(ref busy, 1, 0) != 0) return;
            try
            {
                if (retry > 0) --retry;
                else if (ThreadPool.QueueUserWorkItem(collect)) return;
            }
            catch { }
            Interlocked.Exchange(ref busy, 0);
        }

        void ReadGpu(object ignored)
        {
            try
            {
                if (closed) return;
                if (category == null) category = new PerformanceCounterCategory("GPU Process Memory");
                var snapshot = category.ReadCategory();
                var dedicated = snapshot["Dedicated Usage"];
                var shared = snapshot["Shared Usage"];
                if (dedicated == null || shared == null) { retry = 14; return; }
                long d = 0, s = 0;
                bool found = false;
                foreach (InstanceData row in dedicated.Values)
                {
                    // Le '_' après le PID exclut notamment le PID 1234 pour 123.
                    if (!row.InstanceName.StartsWith(prefix, StringComparison.OrdinalIgnoreCase)) continue;
                    var other = shared[row.InstanceName];
                    if (other == null || row.RawValue < 0 || other.RawValue < 0) return;
                    d = checked(d + row.RawValue);
                    s = checked(s + other.RawValue);
                    found = true;
                }
                if (!found) return; // périphérique pas encore créé ou déjà libéré
                lock (sync)
                {
                    if (closed) return;
                    dedicatedMax = Math.Max(dedicatedMax, d);
                    sharedMax = Math.Max(sharedMax, s);
                    gpuRows.Add(DateTimeOffset.Now.ToString("yyyy-MM-dd'T'HH:mm:ss.fffzzz",CultureInfo.InvariantCulture)+";"+MiB(d)+";"+MiB(s));
                    ++gpuSamples;
                }
            }
            catch
            {
                category = null;
                retry = 14; // fournisseur inaccessible, nouvel essai après 30 s
            }
            finally { Interlocked.Exchange(ref busy, 0); }
        }

        static string MiB(long bytes)
        {
            return (bytes / 1048576.0).ToString("F3", CultureInfo.InvariantCulture);
        }

        public void Fin(List<string> rows,List<string> serie=null)
        {
            lock (sync)
            {
                if (closed) return;
                closed = true;
                if (serie!=null&&gpuSamples>0)serie.AddRange(gpuRows);
                if (rows == null) return;
                if (gpuSamples > 0)
                {
                    rows.Add("gpu_dedicated_max=" + MiB(dedicatedMax));
                    rows.Add("gpu_shared_max=" + MiB(sharedMax));
                    rows.Add("gpu_samples=" + gpuSamples.ToString(CultureInfo.InvariantCulture));
                }
                if (ramSamples > 0)
                {
                    rows.Add("ram_available_min=" + MiB(availableMin));
                    rows.Add("ram_available_max=" + MiB(availableMax));
                    rows.Add("ram_samples=" + ramSamples.ToString(CultureInfo.InvariantCulture));
                }
            }
        }

        public void Dispose() { lock (sync) closed = true; }
    }
}
