// HNH Launcher : empreintes SHA-256, suivi d'une opération longue, copie qui se reprend.
using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace Hnh
{
    // Où en est une opération longue. Rempli par le travail (plusieurs fils), lu par la fenêtre.
    sealed class Suivi
    {
        // Un compteur commun pour les flux simultanés. Les contrôles SHA ne comptent pas deux fois.
        internal sealed class Transferts {
            internal long Total, Recus;
            internal int Actifs;
            internal void Debut(long taille){
                Interlocked.Add(ref Total,taille);
                Interlocked.Increment(ref Actifs);
            }
            internal void Fin(){Interlocked.Decrement(ref Actifs);}
        }
        internal readonly Transferts Reseau;
        public Suivi(){Reseau=new Transferts();}
        internal Suivi(Suivi parent){Reseau=parent.Reseau;}
        internal void Recu(int n){Interlocked.Add(ref Reseau.Recus,n);Ajouter(n);}
        long octetsTotal, octetsFaits;
        int fichiersTotal, fichiersFaits;
        volatile string etape = "", courant = "", detail = "";
        readonly Stopwatch chrono = Stopwatch.StartNew();
        readonly object verrou = new object();
        readonly Queue<KeyValuePair<long, long>> mesures = new Queue<KeyValuePair<long, long>>();
        // Pour une étape sans octets à compter (la préparation des shaders) : fait / total.
        public volatile bool SansOctets;
        public long UnitesFaites, UnitesTotal;

        public string Etape { get { return etape; } set { etape = value ?? ""; } }
        public string Courant { get { return courant; } set { courant = value ?? ""; } }
        public string Detail { get { return detail; } set { detail = value ?? ""; } }
        public long OctetsTotal { get { return Interlocked.Read(ref octetsTotal); } }
        public long OctetsFaits { get { return Interlocked.Read(ref octetsFaits); } }
        public int FichiersTotal { get { return fichiersTotal; } }
        public int FichiersFaits { get { return fichiersFaits; } }
        public double Secondes { get { return chrono.Elapsed.TotalSeconds; } }

        public void Commencer(string nouvelleEtape, long totalOctets, int totalFichiers)
        {
            lock (verrou) { mesures.Clear(); }
            Interlocked.Exchange(ref octetsTotal, totalOctets);
            Interlocked.Exchange(ref octetsFaits, 0);
            fichiersTotal = totalFichiers;
            fichiersFaits = 0;
            SansOctets = false;
            etape = nouvelleEtape ?? "";
            courant = "";
            detail = "";
            chrono.Restart();
        }

        public void Ajouter(long octets) { Interlocked.Add(ref octetsFaits, octets); }
        public void FichierFait() { Interlocked.Increment(ref fichiersFaits); }

        public double Part
        {
            get
            {
                if (SansOctets) { long t = Interlocked.Read(ref UnitesTotal); return t > 0 ? Math.Min(1.0, Interlocked.Read(ref UnitesFaites) / (double)t) : 0; }
                long total = OctetsTotal;
                return total > 0 ? Math.Min(1.0, OctetsFaits / (double)total) : 0;
            }
        }

        // Octets par seconde sur les huit dernières secondes (0 : pas encore mesurable).
        public double Debit()
        {
            long maintenant = chrono.ElapsedMilliseconds;
            long faits = OctetsFaits;
            lock (verrou)
            {
                if (mesures.Count == 0 || maintenant - LastKey() >= 250) mesures.Enqueue(new KeyValuePair<long, long>(maintenant, faits));
                while (mesures.Count > 2 && maintenant - mesures.Peek().Key > 8000) mesures.Dequeue();
                var premier = mesures.Peek();
                long dt = maintenant - premier.Key;
                if (dt < 400)
                {
                    // Trop tôt pour une moyenne glissante : la moyenne depuis le début.
                    return maintenant > 200 ? faits * 1000.0 / maintenant : 0;
                }
                return Math.Max(0, (faits - premier.Value) * 1000.0 / dt);
            }
        }

        long LastKey()
        {
            long k = 0;
            foreach (var m in mesures) k = m.Key;
            return k;
        }

        public double SecondesRestantes()
        {
            double d = Debit();
            long reste = OctetsTotal - OctetsFaits;
            if (d <= 0 || reste <= 0) return reste <= 0 ? 0 : double.NaN;
            return reste / d;
        }
    }

    static class Hachage
    {
        public const int Tampon = 4 * 1024 * 1024;

        // SHA-256 d'un fichier, lu d'un bout à l'autre en grands blocs. SHA256Cng : celui de
        // Windows, qui se sert des instructions SHA du processeur quand il les a.
        public static string Fichier(string chemin, Suivi suivi, CancellationToken arret)
        {
            using (var f = new FileStream(chemin, FileMode.Open, FileAccess.Read, FileShare.Read, 4096, FileOptions.SequentialScan))
                return Flux(f, long.MaxValue, suivi, arret);
        }

        public static string Flux(Stream s, long auPlus, Suivi suivi, CancellationToken arret)
        {
            using (var sha = new SHA256Cng())
            {
                byte[] t = new byte[Tampon];
                long reste = auPlus;
                while (reste > 0)
                {
                    arret.ThrowIfCancellationRequested();
                    int n = s.Read(t, 0, (int)Math.Min(t.Length, reste));
                    if (n <= 0) break;
                    sha.TransformBlock(t, 0, n, null, 0);
                    reste -= n;
                    if (suivi != null) suivi.Ajouter(n);
                }
                sha.TransformFinalBlock(t, 0, 0);
                return Texte.Hex(sha.Hash);
            }
        }

        public static string Octets(byte[] o)
        {
            using (var sha = new SHA256Cng()) return Texte.Hex(sha.ComputeHash(o));
        }

        // Plusieurs fichiers, au plus « ensemble » à la fois (deux ou trois sur un SSD, un seul sur un disque dur).
        public static void Plusieurs<T>(IList<T> elements, Func<T, string> chemin, int ensemble, Action<T, string, Exception> resultat, Suivi suivi, CancellationToken arret)
        {
            if (elements.Count == 0) return;
            var file = new ConcurrentQueue<T>(elements);
            int fils = Math.Max(1, Math.Min(ensemble, elements.Count));
            var taches = new Task[fils];
            for (int i = 0; i < fils; i++)
            {
                taches[i] = Task.Factory.StartNew(() =>
                {
                    T e;
                    while (!arret.IsCancellationRequested && file.TryDequeue(out e))
                    {
                        string c = chemin(e);
                        if (suivi != null) suivi.Courant = c;
                        try
                        {
                            string h = Fichier(c, suivi, arret);
                            resultat(e, h, null);
                        }
                        catch (OperationCanceledException) { return; }
                        catch (Exception ex) { resultat(e, null, ex); }
                        if (suivi != null) suivi.FichierFait();
                    }
                }, arret, TaskCreationOptions.LongRunning, TaskScheduler.Default);
            }
            try { Task.WaitAll(taches); }
            catch (AggregateException) { }
            arret.ThrowIfCancellationRequested();
        }
    }

    // Les empreintes déjà calculées d'une installation : (chemin, taille, date) -> SHA-256.
    // Sert à dire tout de suite ce qui est à mettre à jour, sans relire 209 Go.
    sealed class CacheEmpreintes
    {
        sealed class Entree { public long Taille; public long Date; public string Sha; }
        readonly Dictionary<string, Entree> table = new Dictionary<string, Entree>(StringComparer.Ordinal);
        readonly string fichier;
        readonly object verrou = new object();
        bool change;

        CacheEmpreintes(string fichier) { this.fichier = fichier; }

        public static string FichierPour(string installation)
        {
            string id = Hachage.Octets(Encoding.UTF8.GetBytes(Chemins.Propre(installation).ToLowerInvariant())).Substring(0, 12);
            return Path.Combine(Chemins.DonneesAppli, "empreintes-" + id + ".json");
        }

        public static CacheEmpreintes Charger(string installation)
        {
            var c = new CacheEmpreintes(FichierPour(installation));
            try
            {
                if (File.Exists(c.fichier))
                {
                    object o = Json.Lire(File.ReadAllText(c.fichier, Encoding.UTF8));
                    List<object> l = Json.Liste(o, "fichiers");
                    if (l != null)
                        foreach (object e in l)
                        {
                            string cle = Json.Txt(e, "c");
                            string sha = Json.Txt(e, "s");
                            long? t = Json.Entier(e, "t");
                            long? d = Json.Entier(e, "d");
                            if (cle != null && Manifeste.ShaValide(sha) && t != null && d != null) c.table[cle] = new Entree { Taille = t.Value, Date = d.Value, Sha = sha };
                        }
                }
            }
            catch (Exception e) { Journal.Erreur("Cache des empreintes illisible, refait", e); }
            return c;
        }

        public string Chercher(string cle, long taille, DateTime modifieUtc)
        {
            lock (verrou)
            {
                Entree e;
                if (table.TryGetValue(cle, out e) && e.Taille == taille && e.Date == modifieUtc.Ticks) return e.Sha;
                return null;
            }
        }

        public void Noter(string cle, long taille, DateTime modifieUtc, string sha)
        {
            lock (verrou) { table[cle] = new Entree { Taille = taille, Date = modifieUtc.Ticks, Sha = sha }; change = true; }
        }

        public void Oublier(string cle)
        {
            lock (verrou) { if (table.Remove(cle)) change = true; }
        }

        public int Nombre { get { lock (verrou) return table.Count; } }

        public void Enregistrer()
        {
            lock (verrou)
            {
                if (!change) return;
                try
                {
                    var l = new List<object>();
                    foreach (var kv in table) l.Add(new JsonObjet().Avec("c", kv.Key).Avec("t", kv.Value.Taille).Avec("d", kv.Value.Date).Avec("s", kv.Value.Sha));
                    Directory.CreateDirectory(Path.GetDirectoryName(fichier));
                    string tmp = fichier + ".tmp";
                    File.WriteAllText(tmp, Json.Ecrire(new JsonObjet().Avec("format", 1L).Avec("fichiers", l), false), new UTF8Encoding(false));
                    Natif.Remplacer(tmp, fichier);
                    change = false;
                }
                catch (Exception e) { Journal.Erreur("Cache des empreintes non enregistré", e); }
            }
        }
    }

    sealed class ResultatCopie
    {
        public bool Reussi;
        public bool Annule;
        public string Erreur;
        public long OctetsEcrits;    // écrits pendant cet appel
        public long OctetsRepris;    // déjà dans le fichier partiel, gardés
        public bool Recommence;      // une première copie avait une mauvaise empreinte
        public string Sha256;
        public double Secondes;
    }

    // Copie d'un fichier vers « <nom>.partiel », par blocs, vidée régulièrement sur le disque.
    // Une copie interrompue reprend du fichier partiel : ce qui s'y trouve est relu (pour
    // continuer le calcul de l'empreinte), puis la copie continue. L'empreinte du fichier entier
    // est comparée à celle du manifeste, et alors seulement le fichier prend son vrai nom.
    static class Copie
    {
        public const int Bloc = 4 * 1024 * 1024;
        // Le fichier partiel est vidé sur le disque chaque fois qu'il passe un multiple de cette
        // taille. À la reprise, on ne garde que ce qui précède le dernier multiple passé : c'est
        // la seule partie dont on sait qu'elle est sur le disque (coupure de courant comprise).
        public const long Vidage = 64L * 1024 * 1024;
        public const string Suffixe = ".partiel";

        // Essai : appelé après chaque bloc écrit, avec la destination et la taille du fichier partiel.
        public static Action<string, long> PointDeControle;

        public static long ReprisePossible(string destination, long taille)
        {
            try
            {
                var i = new FileInfo(destination + Suffixe);
                if (!i.Exists || i.Length <= 0 || i.Length > taille) return 0;
                return ((i.Length - 1) / Vidage) * Vidage;
            }
            catch { return 0; }
        }

        public static ResultatCopie Copier(Func<long, Stream> ouvrirSource, string destination, long taille, string shaAttendu, DateTime modifieUtc, Suivi suivi, CancellationToken arret)
        {
            var r = new ResultatCopie();
            var sw = Stopwatch.StartNew();
            string partiel = destination + Suffixe;
            for (int tentative = 0; tentative < 2; tentative++)
            {
                long comptes = 0;
                try
                {
                    long repris, ecrits;
                    string sha = Tenter(ouvrirSource, partiel, destination, taille, tentative > 0, suivi, arret, ref comptes, out repris, out ecrits);
                    r.OctetsRepris = repris;
                    r.OctetsEcrits += ecrits;
                    r.Sha256 = sha;
                    if (shaAttendu != null && !string.Equals(sha, shaAttendu, StringComparison.OrdinalIgnoreCase))
                    {
                        try { File.Delete(partiel); } catch { }
                        if (tentative == 0)
                        {
                            r.Recommence = true;
                            if (suivi != null) suivi.Ajouter(-comptes);
                            Journal.Alerte("Empreinte différente après copie de " + destination + " (attendue " + shaAttendu + ", obtenue " + sha + ") : nouvelle copie depuis le début");
                            continue;
                        }
                        r.Erreur = "le fichier copié n'a pas l'empreinte du manifeste, même après une seconde copie (source abîmée ou manifeste ancien)";
                        break;
                    }
                    if (modifieUtc != DateTime.MinValue) { try { File.SetLastWriteTimeUtc(partiel, modifieUtc); } catch { } }
                    Natif.Remplacer(partiel, destination);
                    r.Reussi = true;
                    break;
                }
                catch (OperationCanceledException)
                {
                    r.Annule = true;
                    r.Erreur = "copie arrêtée ; elle reprendra où elle en était";
                    break;
                }
                catch (IOException e) { r.Erreur = e.Message; break; }
                catch (UnauthorizedAccessException e) { r.Erreur = e.Message; break; }
            }
            r.Secondes = sw.Elapsed.TotalSeconds;
            return r;
        }

        sealed class Morceau { public byte[] Octets; public int N; }

        static string Tenter(Func<long, Stream> ouvrirSource, string partiel, string destination, long taille, bool depuisZero, Suivi suivi, CancellationToken arret, ref long comptes, out long repris, out long ecrits)
        {
            repris = 0;
            ecrits = 0;
            Directory.CreateDirectory(Path.GetDirectoryName(partiel));
            using (var sha = new SHA256Cng())
            {
                long debut = 0;
                if (!depuisZero && File.Exists(partiel))
                {
                    long sur = ReprisePossible(destination, taille);
                    if (sur > 0)
                    {
                        // Ce qui est déjà là est relu pour reprendre le calcul de l'empreinte.
                        using (var f = new FileStream(partiel, FileMode.Open, FileAccess.Read, FileShare.Read, 4096, FileOptions.SequentialScan))
                        {
                            byte[] t = new byte[Bloc];
                            long reste = sur;
                            while (reste > 0)
                            {
                                arret.ThrowIfCancellationRequested();
                                int n = f.Read(t, 0, (int)Math.Min(t.Length, reste));
                                if (n <= 0) throw new IOException("le fichier partiel est plus court que prévu : " + partiel);
                                sha.TransformBlock(t, 0, n, null, 0);
                                reste -= n;
                                comptes += n;
                                if (suivi != null) suivi.Ajouter(n);
                            }
                        }
                        debut = sur;
                    }
                    using (var f = new FileStream(partiel, FileMode.Open, FileAccess.Write, FileShare.None)) f.SetLength(debut);
                }
                repris = debut;

                var file = new BlockingCollection<Morceau>(4);
                var libres = new ConcurrentBag<byte[]>();
                Exception fauteLecture = null;
                using (var interne = CancellationTokenSource.CreateLinkedTokenSource(arret))
                using (Stream source = ouvrirSource(debut))
                using (var sortie = new FileStream(partiel, debut > 0 ? FileMode.Open : FileMode.Create, FileAccess.Write, FileShare.Read, 4096, FileOptions.SequentialScan))
                {
                    sortie.Seek(debut, SeekOrigin.Begin);
                    CancellationToken jeton = interne.Token;
                    long aLire = taille - debut;
                    Task lecteur = Task.Factory.StartNew(() =>
                    {
                        try
                        {
                            long reste = aLire;
                            // (Un octet de plus que prévu est demandé à la fin : une source plus longue que le manifeste se voit.)
                            while (!jeton.IsCancellationRequested)
                            {
                                byte[] t;
                                if (!libres.TryTake(out t)) t = new byte[Bloc];
                                int voulu = (int)Math.Min(t.Length, reste > 0 ? reste : 1);
                                int n = 0;
                                while (n < voulu)
                                {
                                    int lu = source.Read(t, n, voulu - n);
                                    if (lu <= 0) break;
                                    n += lu;
                                }
                                if (n <= 0) break;
                                reste -= n;
                                file.Add(new Morceau { Octets = t, N = n }, jeton);
                                if (reste < 0) break;
                            }
                        }
                        catch (OperationCanceledException) { }
                        catch (Exception e) { fauteLecture = e; }
                        finally { file.CompleteAdding(); }
                    }, CancellationToken.None, TaskCreationOptions.LongRunning, TaskScheduler.Default);

                    long position = debut;
                    try
                    {
                        foreach (Morceau m in file.GetConsumingEnumerable())
                        {
                            arret.ThrowIfCancellationRequested();
                            sha.TransformBlock(m.Octets, 0, m.N, null, 0);
                            sortie.Write(m.Octets, 0, m.N);
                            long avant = position;
                            position += m.N;
                            ecrits += m.N;
                            comptes += m.N;
                            if (suivi != null) suivi.Ajouter(m.N);
                            libres.Add(m.Octets);
                            if (avant / Vidage != position / Vidage) sortie.Flush(true);
                            Action<string, long> point = PointDeControle;
                            if (point != null) { sortie.Flush(); point(destination, position); }
                        }
                        // (Arrêt demandé pendant que le lecteur attendait : rien à finir.)
                        arret.ThrowIfCancellationRequested();
                        sortie.Flush(true);
                    }
                    finally
                    {
                        interne.Cancel();
                        // Le lecteur peut attendre une place dans la file : on la vide pour qu'il sorte.
                        Morceau reste;
                        while (file.TryTake(out reste)) { }
                        try { lecteur.Wait(5000); } catch { }
                    }
                    if (fauteLecture != null) throw new IOException("lecture de la source interrompue : " + fauteLecture.Message, fauteLecture);
                    if (position != taille) throw new IOException("la source donne " + Texte.Nombre(position) + " octets au lieu de " + Texte.Nombre(taille) + " : elle ne correspond pas à son manifeste");
                }
                sha.TransformFinalBlock(new byte[0], 0, 0);
                return Texte.Hex(sha.Hash);
            }
        }
    }
}
