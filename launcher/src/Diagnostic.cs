// HNH Launcher : l'analyse du PC et sa comparaison avec la configuration minimale et recommandée.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Management;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32;

namespace Hnh
{
    sealed class InfoDisque
    {
        public string Genre = "inconnu";   // « SSD », « disque dur », « inconnu »
        public string Bus = "";            // « NVMe », « SATA », « USB », « réseau »…
        public string Modele = "";
        public bool Fixe;
        public bool EstSsd { get { return Genre == "SSD"; } }
        public bool EstDisqueDur { get { return Genre == "disque dur"; } }
        public bool Nvme { get { return Bus == "NVMe"; } }

        public string Phrase
        {
            get
            {
                string g = Genre == "inconnu" ? "inconnu (Windows ne le dit pas)" : Genre;
                if (Genre == "SSD" && Bus.Length > 0) g = "SSD " + Bus;
                else if (Bus.Length > 0) g += ", " + Bus;
                if (Modele.Length > 0) g += " (" + Modele + ")";
                return g;
            }
        }
    }

    static class Disques
    {
        static readonly Dictionary<string, InfoDisque> connus = new Dictionary<string, InfoDisque>(StringComparer.OrdinalIgnoreCase);

        // SSD ou disque dur, pour le disque qui porte ce chemin. Demandé à Windows
        // (root\Microsoft\Windows\Storage : MSFT_Partition donne le numéro du disque d'une lettre,
        // MSFT_PhysicalDisk son genre).
        public static InfoDisque Pour(string chemin)
        {
            string racine;
            try { racine = Path.GetPathRoot(Path.GetFullPath(chemin)) ?? ""; } catch { racine = ""; }
            lock (connus)
            {
                InfoDisque d;
                if (connus.TryGetValue(racine, out d)) return d;
            }
            InfoDisque info = Chercher(racine);
            lock (connus) connus[racine] = info;
            return info;
        }

        static InfoDisque Chercher(string racine)
        {
            var info = new InfoDisque();
            if (racine.StartsWith("\\\\", StringComparison.Ordinal)) { info.Bus = "réseau"; return info; }
            if (racine.Length < 2 || racine[1] != ':') return info;
            uint type = 0;
            try { type = Natif.GetDriveType(racine); } catch { }
            if (type == 4) { info.Bus = "réseau"; return info; }
            info.Fixe = type == 3;
            char lettre = char.ToUpperInvariant(racine[0]);
            try
            {
                var portee = new ManagementScope(@"\\.\root\Microsoft\Windows\Storage");
                portee.Connect();
                int numero = -1;
                using (var q = new ManagementObjectSearcher(portee, new ObjectQuery("SELECT DiskNumber, DriveLetter FROM MSFT_Partition")))
                using (ManagementObjectCollection res = q.Get())
                    foreach (ManagementBaseObject p in res)
                    {
                        object l = p["DriveLetter"];
                        if (l == null) continue;
                        char c;
                        try { c = Convert.ToChar(l); } catch { continue; }
                        if (char.ToUpperInvariant(c) == lettre) { numero = Convert.ToInt32(p["DiskNumber"]); break; }
                    }
                if (numero < 0) return info;
                using (var q = new ManagementObjectSearcher(portee, new ObjectQuery("SELECT DeviceId, MediaType, BusType, SpindleSpeed, FriendlyName FROM MSFT_PhysicalDisk")))
                using (ManagementObjectCollection res = q.Get())
                    foreach (ManagementBaseObject d in res)
                    {
                        if (Convert.ToString(d["DeviceId"]) != numero.ToString(CultureInfo.InvariantCulture)) continue;
                        int media = d["MediaType"] == null ? 0 : Convert.ToInt32(d["MediaType"]);
                        int bus = d["BusType"] == null ? 0 : Convert.ToInt32(d["BusType"]);
                        long tours = d["SpindleSpeed"] == null ? -1 : Convert.ToInt64(d["SpindleSpeed"]);
                        info.Modele = (Convert.ToString(d["FriendlyName"]) ?? "").Trim();
                        switch (bus)
                        {
                            case 17: info.Bus = "NVMe"; break;
                            case 11: info.Bus = "SATA"; break;
                            case 7: info.Bus = "USB"; break;
                            case 10: info.Bus = "SAS"; break;
                            case 8: info.Bus = "RAID"; break;
                            case 12: info.Bus = "carte SD"; break;
                            default: info.Bus = ""; break;
                        }
                        if (media == 4 || bus == 17) info.Genre = "SSD";
                        else if (media == 3) info.Genre = "disque dur";
                        else if (tours > 0 && tours < uint.MaxValue) info.Genre = "disque dur";
                        break;
                    }
            }
            catch (Exception e) { Journal.Alerte("Genre du disque " + racine + " non lu : " + e.Message); }
            return info;
        }
    }

    sealed class CarteGraphique
    {
        public string Nom = "";
        public string Fabricant = "";      // « nvidia », « amd », « intel », « »
        public string PiloteWindows = "";  // 32.0.16.2147
        public string Pilote = "";         // 621.47 pour NVIDIA, sinon la version de Windows
        public DateTime? PiloteDate;
        public long MemoireDediee;         // octets ; 0 : inconnue
        public string SourceMemoire = "";
        public bool Materielle;            // une vraie carte (PCI), pas un écran virtuel
        public bool Choisie;
        public string Identifiant = "";

        public string PagePilote
        {
            get { return Fabricant == "nvidia" ? "nvidia.com/drivers" : Fabricant == "amd" ? "amd.com/support" : Fabricant == "intel" ? "intel.com/download-center" : ""; }
        }

        public string AdressePilote
        {
            get { return Fabricant == "nvidia" ? "https://www.nvidia.com/drivers" : Fabricant == "amd" ? "https://www.amd.com/support" : Fabricant == "intel" ? "https://www.intel.com/download-center" : ""; }
        }

        public string NomFabricant
        {
            get { return Fabricant == "nvidia" ? "NVIDIA" : Fabricant == "amd" ? "AMD" : Fabricant == "intel" ? "Intel" : "le fabricant de la carte"; }
        }
    }

    // Ce que « victory.exe hardware » répond (quand cette commande existe) : tout champ peut manquer.
    sealed class MaterielOutil
    {
        public bool Disponible;
        public string Raison = "";
        public string Brut = "";
        public string Build = "";
        public string Prereglage = "";
        public string PrereglagePourquoi = "";
        public string CarteNom = "";
        public long? CarteMemoireMo;
        public string Pilote = "";
        public bool? D3d12;
        public string NiveauDx12 = "";
        public string ModeleShaders = "";
        public bool? MeshShaders, SamplerFeedback, Raytracing, Ultimate, GpuUploadHeaps, ResizableBar;
        public long? VrsTier;
        public readonly List<BesoinOutil> Besoins = new List<BesoinOutil>();
    }

    sealed class BesoinOutil
    {
        public string Quoi = "";
        public bool? Rempli;
        public bool Bloquant;
        public string Texte = "";
    }

    enum Gravite { Bon, Limite, Bloque, NonVerifie }

    sealed class Constat
    {
        public Gravite G;
        public string Cle;
        public string Texte;
        public Constat(Gravite g, string cle, string texte) { G = g; Cle = cle; Texte = texte; }
    }

    // Les seuils : outil\configuration-requise.json s'il existe, sinon ceux fournis avec le launcher.
    sealed class Exigences
    {
        readonly JsonObjet racine;
        public string Origine = "";

        Exigences(JsonObjet o) { racine = o; }

        public static Exigences Charger(string racineInstallation)
        {
            if (!string.IsNullOrEmpty(racineInstallation))
            {
                string f = Path.Combine(racineInstallation, "outil", "configuration-requise.json");
                try
                {
                    if (File.Exists(f))
                    {
                        var o = Json.Lire(File.ReadAllText(f, Encoding.UTF8)) as JsonObjet;
                        if (o != null) return new Exigences(o) { Origine = f };
                    }
                }
                catch (Exception e) { Journal.Erreur("configuration-requise.json illisible, valeurs du launcher utilisées", e); }
            }
            byte[] defaut = Installation.Ressource("configuration-requise.json");
            JsonObjet d = defaut == null ? new JsonObjet() : Json.Lire(Encoding.UTF8.GetString(defaut)) as JsonObjet;
            return new Exigences(d ?? new JsonObjet()) { Origine = "valeurs fournies avec le launcher" };
        }

        public double Nombre(string groupe, string cle, double defaut)
        {
            JsonObjet o = Json.Obj(Json.Obj(racine, groupe), cle);
            object brut = Json.Champ(o, "valeur");
            if (brut is bool) return (bool)brut ? 1 : 0;
            double? v = Json.Reel(o, "valeur");
            return v ?? defaut;
        }

        public bool Verifie(string groupe, string cle)
        {
            return Json.Bool(Json.Obj(Json.Obj(racine, groupe), cle), "verifie") ?? false;
        }

        public string PiloteConseille(string fabricant)
        {
            return Json.Txt(Json.Obj(Json.Obj(racine, "pilotes"), fabricant), "version_conseillee", "") ?? "";
        }

        // « (seuil provisoire) » tant que la valeur n'a pas été confirmée.
        public string Note(string groupe, string cle)
        {
            return Verifie(groupe, cle) ? "" : " (seuil provisoire)";
        }
    }

    sealed class Diagnostic
    {
        public DateTime Quand = DateTime.Now;
        public string Machine = Environment.MachineName;
        public string WindowsNom = "", WindowsVersion = "";
        public int WindowsBuild, WindowsUbr;
        public bool Windows64;
        public string CpuNom = "";
        public int Coeurs, Fils, CoeursRapides, CoeursEconomes;
        public bool Avx2;
        public long RamInstallee, RamUtilisable, RamLibre;
        public readonly List<CarteGraphique> Cartes = new List<CarteGraphique>();
        public CarteGraphique Choisie;
        // (1.7.1) La carte que DXGI donne en premier, comme VODKA la choisit, et sa mémoire dédiée (ConfigPc) ; null : pas lue.
        public Dxgi.Carte CarteDx;
        public string Installation = "";
        public bool InstallationPresente;
        public string VolumeInstallation = "", VolumeDonnees = "";
        public long LibreInstallation = -1, LibreDonnees = -1, TailleInstallee;
        public InfoDisque Disque = new InfoDisque();
        public MaterielOutil Outil = new MaterielOutil();
        public string VersionOutil = "";
        public readonly List<string> DllImportees = new List<string>();
        public readonly List<string> DllManquantes = new List<string>();
        public string PrerequisTexte = "";
        public readonly List<Constat> Constats = new List<Constat>();
        public string Prereglage = "";
        public string PrereglagePourquoi = "";
        public string OrigineSeuils = "";
        public double Secondes;

        public IEnumerable<Constat> De(Gravite g) { return Constats.Where(c => c.G == g); }
        public int Nombre(Gravite g) { return Constats.Count(c => c.G == g); }

        public static string NomPrereglage(string cle)
        {
            switch (cle)
            {
                case "series-x": return "Series X (qualité maximale)";
                case "intermediaire": return "Intermédiaire";
                case "series-s": return "Series S (petites configurations)";
                case "tres-bas": return "Très bas (dernier recours)";
                default: return cle;
            }
        }

        public string VersTexte()
        {
            var sb = new StringBuilder();
            sb.AppendLine("DIAGNOSTIC DE CE PC, le " + Quand.ToString("dd/MM/yyyy à HH:mm", Texte.Fr));
            sb.AppendLine();
            Groupe(sb, "CE QUI BLOQUE", Gravite.Bloque, "Rien ne bloque.");
            Groupe(sb, "CE QUI LIMITE LES PERFORMANCES", Gravite.Limite, "Rien de notable.");
            Groupe(sb, "CE QUI EST BON", Gravite.Bon, "(rien)");
            if (Nombre(Gravite.NonVerifie) > 0) Groupe(sb, "CE QUI N'A PAS PU ÊTRE VÉRIFIÉ", Gravite.NonVerifie, "");
            sb.AppendLine("PRÉRÉGLAGE CONSEILLÉ");
            sb.AppendLine("  " + NomPrereglage(Prereglage) + " : " + PrereglagePourquoi);
            sb.AppendLine();
            sb.AppendLine("DÉTAIL");
            sb.AppendLine("  Windows        : " + WindowsNom + " " + WindowsVersion + " (build " + WindowsBuild + "." + WindowsUbr + "), " + (Windows64 ? "64 bits" : "32 bits"));
            sb.AppendLine("  Processeur     : " + CpuNom);
            sb.AppendLine("                   " + Coeurs + " cœurs" + (CoeursEconomes > 0 ? " (" + CoeursRapides + " rapides, " + CoeursEconomes + " économes)" : "") + ", " + Fils + " fils d'exécution, AVX2 : " + (Avx2 ? "oui" : "non"));
            sb.AppendLine("  Mémoire (RAM)  : " + Texte.Go(RamInstallee) + " installés, " + Texte.Go(RamLibre) + " libres en ce moment");
            foreach (CarteGraphique c in Cartes)
            {
                sb.AppendLine("  Carte graphique: " + c.Nom + (c.Choisie ? "  [celle du jeu]" : "") + (c.Materielle ? "" : "  [écran virtuel]"));
                // (Pour la carte du jeu : le nombre de DirectX, celui du constat et du préréglage ; celui de
                // Windows, un peu plus grand sur certaines cartes, est dit à côté.)
                string dediee = c.MemoireDediee > 0 ? Texte.Go(c.MemoireDediee) : "inconnue";
                if (c.Choisie && Outil.Disponible && Outil.CarteMemoireMo.HasValue && Outil.CarteMemoireMo.Value > 0)
                {
                    string selonOutil = (Outil.CarteMemoireMo.Value / 1024.0).ToString("0.0", Texte.Fr) + " Go";
                    if (selonOutil != dediee) dediee = selonOutil + " d'après DirectX" + (c.MemoireDediee > 0 ? " (" + dediee + " d'après Windows)" : "");
                }
                sb.AppendLine("                   mémoire dédiée : " + dediee + " ; pilote " + c.Pilote
                    + (c.Pilote != c.PiloteWindows && c.PiloteWindows.Length > 0 ? " (" + c.PiloteWindows + " pour Windows)" : "") + (c.PiloteDate.HasValue ? " du " + c.PiloteDate.Value.ToString("dd/MM/yyyy", Texte.Fr) : ""));
            }
            if (Cartes.Count == 0) sb.AppendLine("  Carte graphique: aucune trouvée");
            sb.AppendLine("  Carte (DXGI)   : " + (CarteDx != null ? CarteDx.Nom + ", " + Texte.Go(CarteDx.Memoire) + " de mémoire dédiée (ordre « " + CarteDx.Ordre + " », celle que prend VODKA)" : "non lue"));
            ConfigPc config = ConfigPc.De(this);
            sb.AppendLine("  Config du PC   : " + config.Phrase() + (config.NomsPrereglages().Count > 0 ? " Préréglages : " + string.Join(" et ", config.NomsPrereglages()) + "." : ""));
            sb.AppendLine("  DirectX 12     : " + (Outil.Disponible
                ? "niveau " + Vide(Outil.NiveauDx12) + ", shader model " + Vide(Outil.ModeleShaders) + ", mesh shaders : " + OuiNon(Outil.MeshShaders) + ", DX12 Ultimate : " + OuiNon(Outil.Ultimate) + ", Resizable BAR : " + OuiNon(Outil.ResizableBar ?? Outil.GpuUploadHeaps)
                : "non vérifié avec cette version de l'outil"));
            sb.AppendLine("  Installation   : " + (Installation.Length > 0 ? Installation + (InstallationPresente ? " (" + Texte.Taille(TailleInstallee) + " installés, outil " + Vide(VersionOutil) + ")" : " (pas encore installée)") : "aucune"));
            sb.AppendLine("  Disque du jeu  : " + VolumeInstallation + " " + (LibreInstallation >= 0 ? Texte.Taille(LibreInstallation) + " libres" : "place libre inconnue") + " ; " + Disque.Phrase);
            sb.AppendLine("  Disque du cache: " + VolumeDonnees + " " + (LibreDonnees >= 0 ? Texte.Taille(LibreDonnees) + " libres" : "place libre inconnue") + " (%LOCALAPPDATA%, cache des shaders)");
            sb.AppendLine("  Prérequis      : " + PrerequisTexte);
            sb.AppendLine("  Seuils         : " + OrigineSeuils);
            sb.AppendLine("  Commande « hardware » de l'outil : " + (Outil.Disponible ? "disponible (build " + Vide(Outil.Build) + ")" : "non disponible (" + Outil.Raison + ")"));
            return sb.ToString();
        }

        static string Vide(string s) { return string.IsNullOrEmpty(s) ? "inconnu" : s; }
        static string OuiNon(bool? b) { return b == null ? "inconnu" : b.Value ? "oui" : "non"; }

        void Groupe(StringBuilder sb, string titre, Gravite g, string siVide)
        {
            sb.AppendLine(titre);
            int n = 0;
            foreach (Constat c in De(g)) { sb.AppendLine("  - " + c.Texte); n++; }
            if (n == 0 && siVide.Length > 0) sb.AppendLine("  " + siVide);
            sb.AppendLine();
        }

        public JsonObjet VersJson()
        {
            var o = new JsonObjet();
            o["date"] = Quand.ToString("yyyy-MM-ddTHH:mm:ss");
            o["machine"] = Machine;
            o["windows"] = new JsonObjet().Avec("nom", WindowsNom).Avec("version", WindowsVersion).Avec("build", (long)WindowsBuild).Avec("ubr", (long)WindowsUbr).Avec("x64", Windows64);
            o["processeur"] = new JsonObjet().Avec("nom", CpuNom).Avec("coeurs", (long)Coeurs).Avec("coeurs_rapides", (long)CoeursRapides).Avec("coeurs_economes", (long)CoeursEconomes).Avec("fils", (long)Fils).Avec("avx2", Avx2);
            o["ram"] = new JsonObjet().Avec("installee_octets", RamInstallee).Avec("utilisable_octets", RamUtilisable).Avec("libre_octets", RamLibre);
            var cartes = new List<object>();
            foreach (CarteGraphique c in Cartes)
                cartes.Add(new JsonObjet().Avec("nom", c.Nom).Avec("fabricant", c.Fabricant).Avec("pilote", c.Pilote).Avec("pilote_windows", c.PiloteWindows)
                    .Avec("pilote_date", c.PiloteDate.HasValue ? c.PiloteDate.Value.ToString("yyyy-MM-dd") : null).Avec("memoire_dediee_octets", c.MemoireDediee)
                    .Avec("origine_memoire", c.SourceMemoire).Avec("materielle", c.Materielle).Avec("choisie", c.Choisie));
            o["cartes_graphiques"] = cartes;
            o["carte_dxgi"] = CarteDx == null ? null : new JsonObjet().Avec("nom", CarteDx.Nom).Avec("fabricant", (long)CarteDx.Fabricant).Avec("modele", (long)CarteDx.Modele)
                .Avec("memoire_dediee_octets", CarteDx.Memoire).Avec("ordre", CarteDx.Ordre);
            ConfigPc cfg = ConfigPc.De(this);
            o["config_pc"] = new JsonObjet().Avec("niveau", cfg.Niveau).Avec("image", cfg.CleImage).Avec("mode_ram", cfg.ModeRam).Avec("indice", cfg.Indice.HasValue ? (object)(long)cfg.Indice.Value : null)
                .Avec("variables", cfg.Variables.Cast<object>().ToList()).Avec("pourquoi", cfg.Pourquoi);
            o["installation"] = new JsonObjet().Avec("dossier", Installation).Avec("presente", InstallationPresente).Avec("taille_octets", TailleInstallee).Avec("outil", VersionOutil)
                .Avec("volume", VolumeInstallation).Avec("libre_octets", LibreInstallation).Avec("disque_genre", Disque.Genre).Avec("disque_bus", Disque.Bus).Avec("disque_modele", Disque.Modele);
            o["donnees"] = new JsonObjet().Avec("volume", VolumeDonnees).Avec("libre_octets", LibreDonnees);
            o["directx12"] = new JsonObjet().Avec("verifie", Outil.Disponible).Avec("niveau", Outil.NiveauDx12).Avec("shader_model", Outil.ModeleShaders)
                .Avec("mesh_shaders", Outil.MeshShaders).Avec("ultimate", Outil.Ultimate).Avec("resizable_bar", Outil.ResizableBar ?? Outil.GpuUploadHeaps).Avec("raison", Outil.Raison);
            o["prerequis"] = new JsonObjet().Avec("texte", PrerequisTexte).Avec("dll_importees", DllImportees.Cast<object>().ToList()).Avec("dll_manquantes", DllManquantes.Cast<object>().ToList());
            var constats = new List<object>();
            foreach (Constat c in Constats)
                constats.Add(new JsonObjet().Avec("groupe", c.G == Gravite.Bloque ? "bloque" : c.G == Gravite.Limite ? "limite" : c.G == Gravite.Bon ? "bon" : "non_verifie").Avec("cle", c.Cle).Avec("texte", c.Texte));
            o["constats"] = constats;
            o["prereglage"] = new JsonObjet().Avec("valeur", Prereglage).Avec("pourquoi", PrereglagePourquoi);
            o["seuils"] = OrigineSeuils;
            return o;
        }
    }

    static class Diagnostiquer
    {
        const int PF_AVX2 = 40;

        // (1.7.1) Le matériel seulement (processeur, mémoire, cartes, DXGI), pour la config de ce PC quand le diagnostic
        // complet n'est pas encore fait.
        // Relever uniquement les cœurs et la mémoire au départ de la partie, sans requête WMI.
        internal static Diagnostic RessourcesJeu()
        {
            var d = new Diagnostic();
            Essayer("processeur", () => LireProcesseur(d));
            Essayer("mémoire", () => LireMemoire(d));
            return d;
        }

        public static Diagnostic Materiel()
        {
            var d = new Diagnostic();
            Essayer("processeur", () => LireProcesseur(d));
            Essayer("mémoire", () => LireMemoire(d));
            Essayer("cartes graphiques", () => LireCartes(d));
            Essayer("carte graphique (DXGI)", () => {
                d.CarteDx = Dxgi.Lire();
                if (d.Choisie == null && d.CarteDx != null) {
                    var dx=d.CarteDx;
                    d.Choisie=new CarteGraphique {
                        Nom=dx.Nom, MemoireDediee=dx.Memoire, SourceMemoire="DXGI",
                        Fabricant=dx.Fabricant == 0x10de ? "nvidia" : dx.Fabricant==0x1002 ? "amd" : dx.Fabricant==0x8086 ? "intel" : "",
                        Materielle=true, Choisie=true
                    };
                    d.Cartes.Add(d.Choisie);
                }
            });
            Action<Diagnostic> essai = MaterielEssai;
            if (essai != null) { d.CarteDx = null; essai(d); }
            return d;
        }

        // Les cartes graphiques seulement (l'installation en un clic les regarde avant de copier le jeu).
        public static Diagnostic Cartes()
        {
            var d = new Diagnostic();
            Essayer("cartes graphiques", () => LireCartes(d));
            return d;
        }

        // (Aperçus « autre PC » seulement, revue 55, point 2.7 : le processeur, la mémoire et la carte d'un
        // autre PC remplacent ceux de ce PC, avant la comparaison ; jamais en dehors d'un essai.)
        internal static Action<Diagnostic> MaterielEssai;

        // « exeOutil » : pour un essai, un autre programme que outil\victory.exe pour la commande « hardware ».
        public static Diagnostic Faire(string racineInstallation, string exeOutil = null, ReglagesAppli reglages = null)
        {
            var sw = Stopwatch.StartNew();
            var d = new Diagnostic();
            Essayer("Windows", () => LireWindows(d));
            Essayer("processeur", () => LireProcesseur(d));
            Essayer("mémoire", () => LireMemoire(d));
            Essayer("cartes graphiques", () => LireCartes(d));
            Essayer("carte graphique (DXGI)", () => {
                d.CarteDx = Dxgi.Lire();
                if (d.Choisie == null && d.CarteDx != null) {
                    var dx=d.CarteDx;
                    d.Choisie=new CarteGraphique {
                        Nom=dx.Nom, MemoireDediee=dx.Memoire, SourceMemoire="DXGI",
                        Fabricant=dx.Fabricant == 0x10de ? "nvidia" : dx.Fabricant==0x1002 ? "amd" : dx.Fabricant==0x8086 ? "intel" : "",
                        Materielle=true, Choisie=true
                    };
                    d.Cartes.Add(d.Choisie);
                }
            });
            Action<Diagnostic> essai = MaterielEssai;
            // (Le matériel d'un autre PC remplace celui-ci : la carte de DXGI, celle de ce PC, n'en fait pas partie.)
            if (essai != null) { d.CarteDx = null; essai(d); }
            d.Installation = racineInstallation ?? "";
            d.InstallationPresente = Installation.EstUneInstallation(racineInstallation);
            Essayer("disques", () => LireDisques(d));
            string exe = exeOutil ?? (d.InstallationPresente ? Path.Combine(racineInstallation, "outil", "victory.exe") : null);
            Essayer("commande hardware", () => d.Outil = LireMaterielOutil(exe, reglages));
            Essayer("prérequis", () => LirePrerequis(d));
            if (d.InstallationPresente) d.VersionOutil = Installation.VersionOutil(racineInstallation);
            Exigences seuils = Exigences.Charger(d.InstallationPresente ? racineInstallation : null);
            d.OrigineSeuils = seuils.Origine;
            Essayer("comparaison", () => Comparer(d, seuils));
            d.Secondes = sw.Elapsed.TotalSeconds;
            Journal.Info("Diagnostic fait en " + d.Secondes.ToString("0.0", Texte.Fr) + " s : " + d.Nombre(Gravite.Bloque) + " point(s) bloquant(s), " + d.Nombre(Gravite.Limite) + " qui limitent, " + d.Nombre(Gravite.Bon) + " bons, préréglage conseillé " + d.Prereglage);
            return d;
        }

        static void Essayer(string quoi, Action a)
        {
            try { a(); }
            catch (Exception e) { Journal.Erreur("Diagnostic : lecture « " + quoi + " » impossible", e); }
        }

        static void LireWindows(Diagnostic d)
        {
            d.Windows64 = Environment.Is64BitOperatingSystem;
            using (RegistryKey hklm = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64))
            using (RegistryKey k = hklm.OpenSubKey(@"SOFTWARE\Microsoft\Windows NT\CurrentVersion"))
            {
                if (k == null) return;
                int build;
                int.TryParse(Convert.ToString(k.GetValue("CurrentBuildNumber")), out build);
                d.WindowsBuild = build;
                d.WindowsUbr = Convert.ToInt32(k.GetValue("UBR") ?? 0);
                d.WindowsVersion = Convert.ToString(k.GetValue("DisplayVersion") ?? k.GetValue("ReleaseId") ?? "");
                string produit = Convert.ToString(k.GetValue("ProductName") ?? "Windows");
                // (Windows 11 se dit encore « Windows 10 » dans ce champ : c'est le build qui fait foi.)
                if (build >= 22000) produit = produit.Replace("Windows 10", "Windows 11");
                d.WindowsNom = produit.Replace(" Home", " Famille").Replace(" Pro", " Professionnel");
            }
        }

        static void LireProcesseur(Diagnostic d)
        {
            using (RegistryKey k = Registry.LocalMachine.OpenSubKey(@"HARDWARE\DESCRIPTION\System\CentralProcessor\0"))
                if (k != null) d.CpuNom = (Convert.ToString(k.GetValue("ProcessorNameString")) ?? "").Trim();
            d.Avx2 = Natif.IsProcessorFeaturePresent(PF_AVX2);
            d.Fils = Environment.ProcessorCount;
            // Un enregistrement par cœur : sa classe d'efficacité (les cœurs rapides ont la plus haute) et ses fils.
            uint taille = 0;
            Natif.GetLogicalProcessorInformationEx(0, IntPtr.Zero, ref taille);
            if (taille == 0) return;
            IntPtr tampon = Marshal.AllocHGlobal((int)taille);
            try
            {
                if (!Natif.GetLogicalProcessorInformationEx(0, tampon, ref taille)) return;
                var classes = new List<int>();
                int fils = 0;
                int pos = 0;
                while (pos + 8 <= taille)
                {
                    int relation = Marshal.ReadInt32(tampon, pos);
                    int longueur = Marshal.ReadInt32(tampon, pos + 4);
                    if (longueur <= 0) break;
                    if (relation == 0)
                    {
                        classes.Add(Marshal.ReadByte(tampon, pos + 9));
                        int groupes = (ushort)Marshal.ReadInt16(tampon, pos + 30);
                        for (int g = 0; g < groupes; g++)
                        {
                            ulong masque = (ulong)Marshal.ReadInt64(tampon, pos + 32 + g * 16);
                            while (masque != 0) { fils += (int)(masque & 1); masque >>= 1; }
                        }
                    }
                    pos += longueur;
                }
                if (classes.Count == 0) return;
                d.Coeurs = classes.Count;
                if (fils > 0) d.Fils = fils;
                int haute = classes.Max();
                d.CoeursRapides = classes.Count(c => c == haute);
                d.CoeursEconomes = classes.Count - d.CoeursRapides;
            }
            finally { Marshal.FreeHGlobal(tampon); }
        }

        static void LireMemoire(Diagnostic d)
        {
            var m = new Natif.MEMORYSTATUSEX();
            if (Natif.GlobalMemoryStatusEx(m))
            {
                d.RamUtilisable = (long)m.ullTotalPhys;
                d.RamLibre = (long)m.ullAvailPhys;
            }
            ulong ko;
            if (Natif.GetPhysicallyInstalledSystemMemory(out ko) && ko > 0) d.RamInstallee = (long)ko * 1024;
            else d.RamInstallee = d.RamUtilisable;
        }

        static void LireCartes(Diagnostic d)
        {
            using (var q = new ManagementObjectSearcher("SELECT Name, DriverVersion, DriverDate, AdapterRAM, PNPDeviceID, AdapterCompatibility FROM Win32_VideoController"))
            using (ManagementObjectCollection res = q.Get())
                foreach (ManagementBaseObject o in res)
                {
                    var c = new CarteGraphique();
                    c.Nom = (Convert.ToString(o["Name"]) ?? "").Trim();
                    c.PiloteWindows = Convert.ToString(o["DriverVersion"]) ?? "";
                    c.Identifiant = Convert.ToString(o["PNPDeviceID"]) ?? "";
                    c.Materielle = c.Identifiant.StartsWith("PCI\\", StringComparison.OrdinalIgnoreCase);
                    string date = Convert.ToString(o["DriverDate"]);
                    if (!string.IsNullOrEmpty(date)) { try { c.PiloteDate = ManagementDateTimeConverter.ToDateTime(date); } catch { } }
                    string id = c.Identifiant.ToUpperInvariant();
                    string compat = (Convert.ToString(o["AdapterCompatibility"]) ?? "").ToLowerInvariant();
                    if (id.Contains("VEN_10DE") || compat.Contains("nvidia")) c.Fabricant = "nvidia";
                    else if (id.Contains("VEN_1002") || id.Contains("VEN_1022") || compat.Contains("advanced micro") || compat.Contains("amd")) c.Fabricant = "amd";
                    else if (id.Contains("VEN_8086") || compat.Contains("intel")) c.Fabricant = "intel";
                    c.Pilote = c.PiloteWindows;
                    if (c.Fabricant == "nvidia")
                    {
                        // La version telle que NVIDIA l'écrit (621.47) : les cinq derniers chiffres de celle de Windows.
                        string chiffres = c.PiloteWindows.Replace(".", "");
                        if (chiffres.Length >= 5) { string f = chiffres.Substring(chiffres.Length - 5); c.Pilote = f.Substring(0, 3) + "." + f.Substring(3); }
                    }
                    // Win32_VideoController.AdapterRAM s'arrête à 4 Go : la vraie taille est dans le
                    // registre, sous la clé du pilote de la carte (valeur sur 64 bits).
                    long registre = MemoireRegistre(c.Identifiant);
                    if (registre > 0) { c.MemoireDediee = registre; c.SourceMemoire = "registre (HardwareInformation.qwMemorySize)"; }
                    else
                    {
                        try { c.MemoireDediee = Convert.ToInt64(o["AdapterRAM"] ?? 0); } catch { c.MemoireDediee = 0; }
                        c.SourceMemoire = "Win32_VideoController.AdapterRAM (plafonné à 4 Go)";
                    }
                    d.Cartes.Add(c);
                }
            CarteGraphique mieux = null;
            foreach (CarteGraphique c in d.Cartes) if (c.Materielle && (mieux == null || c.MemoireDediee > mieux.MemoireDediee)) mieux = c;
            if (mieux != null) { mieux.Choisie = true; d.Choisie = mieux; }
        }

        static long MemoireRegistre(string identifiant)
        {
            if (string.IsNullOrEmpty(identifiant)) return 0;
            try
            {
                using (RegistryKey hklm = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64))
                {
                    string pilote;
                    using (RegistryKey e = hklm.OpenSubKey(@"SYSTEM\CurrentControlSet\Enum\" + identifiant))
                    {
                        if (e == null) return 0;
                        pilote = Convert.ToString(e.GetValue("Driver"));
                    }
                    if (string.IsNullOrEmpty(pilote)) return 0;
                    using (RegistryKey k = hklm.OpenSubKey(@"SYSTEM\CurrentControlSet\Control\Class\" + pilote))
                    {
                        if (k == null) return 0;
                        object v = k.GetValue("HardwareInformation.qwMemorySize");
                        long n = Entier(v);
                        if (n > 0) return n;
                        return Entier(k.GetValue("HardwareInformation.MemorySize"));
                    }
                }
            }
            catch { return 0; }
        }

        static long Entier(object v)
        {
            if (v == null) return 0;
            if (v is long) return (long)v;
            if (v is int) return (uint)(int)v;
            var o = v as byte[];
            if (o != null)
            {
                if (o.Length >= 8) return BitConverter.ToInt64(o, 0);
                if (o.Length >= 4) return BitConverter.ToUInt32(o, 0);
            }
            try { return Convert.ToInt64(v, CultureInfo.InvariantCulture); } catch { return 0; }
        }

        static void LireDisques(Diagnostic d)
        {
            string ou = d.Installation.Length > 0 ? d.Installation : Path.GetPathRoot(Environment.SystemDirectory);
            d.VolumeInstallation = Chemins.Volume(ou);
            d.LibreInstallation = Chemins.PlaceLibre(ou);
            d.VolumeDonnees = Chemins.Volume(Chemins.LocalAppData);
            d.LibreDonnees = Chemins.PlaceLibre(Chemins.LocalAppData);
            d.Disque = Disques.Pour(ou);
            if (d.InstallationPresente)
            {
                long total = 0;
                foreach (string rel in Installation.Parcourir(d.Installation, false))
                {
                    if (rel.IndexOf('/') < 0 || ParPc.Est(rel)) continue;
                    try { total += new FileInfo(Path.Combine(d.Installation, rel.Replace('/', '\\'))).Length; } catch { }
                }
                d.TailleInstallee = total;
            }
        }

        // « victory.exe hardware » : une ligne JSON sur la sortie, code 0. Toute autre réponse
        // (commande inconnue, texte, délai dépassé) veut dire « pas disponible ».
        public static MaterielOutil LireMaterielOutil(string exe, ReglagesAppli reglages)
        {
            var m = new MaterielOutil();
            if (string.IsNullOrEmpty(exe) || !File.Exists(exe)) { m.Raison = "l'outil n'est pas installé"; return m; }
            string empreinte = "";
            try { var i = new FileInfo(exe); empreinte = i.FullName.ToLowerInvariant() + "|" + i.Length + "|" + i.LastWriteTimeUtc.Ticks; } catch { }
            if (reglages != null && empreinte.Length > 0 && reglages.MaterielAbsentPour == empreinte)
            {
                m.Raison = "cette version de l'outil ne connaît pas la commande « hardware »";
                return m;
            }
            // (Pendant une partie, l'outil n'est pas lancé une seconde fois : rien ne doit gêner le jeu.)
            if (Programmes.JeuEnCours()) { m.Raison = "le jeu tourne : la question sera posée à l'outil quand il sera fermé"; return m; }
            Programmes.Resultat r = Programmes.Executer(exe, "hardware", 20000, null, Path.GetDirectoryName(exe));
            if (r.Probleme != null) { m.Raison = "l'outil n'a pas pu être lancé : " + r.Probleme; return m; }
            if (r.DelaiDepasse) { m.Raison = "l'outil n'a pas répondu en 20 secondes"; return m; }
            m.Brut = r.Sortie.Trim();
            object o = null;
            int debut = m.Brut.IndexOf('{');
            int fin = m.Brut.LastIndexOf('}');
            bool lu = r.Code == 0 && debut >= 0 && fin > debut && Json.Essayer(m.Brut.Substring(debut, fin - debut + 1), out o) && o is JsonObjet;
            if (!lu)
            {
                m.Raison = r.Code != 0 ? "cette version de l'outil ne connaît pas la commande « hardware » (code " + r.Code + ")" : "la réponse de l'outil n'est pas lisible";
                if (reglages != null && r.Code != 0 && empreinte.Length > 0) { reglages.MaterielAbsentPour = empreinte; reglages.Enregistrer(); }
                return m;
            }
            m.Disponible = true;
            m.Build = Json.Txt(o, "build", "") ?? "";
            m.Prereglage = (Json.Txt(o, "preset", "") ?? "").Trim().ToLowerInvariant();
            m.PrereglagePourquoi = Json.Txt(o, "preset_why_fr", "") ?? "";
            List<object> cartes = Json.Liste(o, "adapters");
            object carte = null;
            if (cartes != null)
            {
                foreach (object c in cartes) if (Json.Bool(c, "chosen") == true) carte = c;
                if (carte == null && cartes.Count > 0) carte = cartes[0];
            }
            if (carte != null)
            {
                m.CarteNom = Json.Txt(carte, "name", "") ?? "";
                m.CarteMemoireMo = Json.Entier(carte, "dedicated_mb");
                m.Pilote = Json.Txt(carte, "driver", "") ?? "";
                JsonObjet dx = Json.Obj(carte, "d3d12");
                if (dx != null)
                {
                    m.D3d12 = Json.Bool(dx, "ok");
                    m.NiveauDx12 = (Json.Txt(dx, "feature_level", "") ?? "").Replace('_', '.');
                    m.ModeleShaders = Json.Txt(dx, "shader_model", "") ?? "";
                    m.MeshShaders = Json.Bool(dx, "mesh_shaders");
                    m.SamplerFeedback = Json.Bool(dx, "sampler_feedback");
                    m.Raytracing = Json.Bool(dx, "raytracing");
                    m.Ultimate = Json.Bool(dx, "ultimate");
                    m.GpuUploadHeaps = Json.Bool(dx, "gpu_upload_heaps");
                    m.ResizableBar = Json.Bool(dx, "resizable_bar");
                    m.VrsTier = Json.Entier(dx, "vrs_tier");
                }
            }
            List<object> besoins = Json.Liste(o, "needs");
            if (besoins != null)
                foreach (object b in besoins)
                {
                    if (!(b is JsonObjet)) continue;
                    m.Besoins.Add(new BesoinOutil { Quoi = Json.Txt(b, "what", "") ?? "", Rempli = Json.Bool(b, "met"), Bloquant = Json.Bool(b, "blocking") ?? false, Texte = Json.Txt(b, "text_fr", "") ?? "" });
                }
            return m;
        }

        // Les DLL que victory.exe importe, et celles qui ne se trouvent ni à côté de lui ni dans Windows.
        static void LirePrerequis(Diagnostic d)
        {
            if (!d.InstallationPresente) { d.PrerequisTexte = "à vérifier une fois l'outil installé (rien à installer à part : les fichiers nécessaires sont fournis avec lui)"; return; }
            string exe = Path.Combine(d.Installation, "outil", "victory.exe");
            if (!File.Exists(exe)) { d.PrerequisTexte = "outil\\victory.exe est absent"; return; }
            ImportsPe pe = ImportsPe.Lire(exe);
            if (pe.Erreur != null) { d.PrerequisTexte = "victory.exe illisible : " + pe.Erreur; return; }
            d.DllImportees.AddRange(pe.Dll);
            foreach (string dll in pe.Dll) if (!ImportsPe.Trouvee(dll, Path.GetDirectoryName(exe))) d.DllManquantes.Add(dll);
            d.PrerequisTexte = d.DllManquantes.Count == 0
                ? "rien à installer : les " + pe.Dll.Count + " DLL dont victory.exe a besoin sont toutes là (à côté de lui ou dans Windows)"
                : "il manque " + string.Join(", ", d.DllManquantes) + " (ni à côté de victory.exe, ni dans Windows)";
        }

        static void Comparer(Diagnostic d, Exigences s)
        {
            var c = d.Constats;
            double go = 1073741824.0;

            // Windows
            int buildMin = (int)s.Nombre("minimum", "windows_build", 19041), buildReco = (int)s.Nombre("recommande", "windows_build", 22000);
            string windows = d.WindowsNom + " " + d.WindowsVersion + " (build " + d.WindowsBuild + ")";
            if (!d.Windows64) c.Add(new Constat(Gravite.Bloque, "windows", "Windows : " + windows + " en 32 bits. Il faut un Windows 64 bits."));
            else if (d.WindowsBuild > 0 && d.WindowsBuild < buildMin) c.Add(new Constat(Gravite.Bloque, "windows", "Windows : " + windows + " est trop ancien. Il faut au moins Windows 10 version 2004 (build " + buildMin + ")" + s.Note("minimum", "windows_build") + " : fais les mises à jour de Windows."));
            else if (d.WindowsBuild > 0 && d.WindowsBuild < buildReco)
            {
                // Sous Windows 10 l'outil a besoin du Direct3D 12 récent de Microsoft à côté de lui
                // (dossier D3D12). Lancé par nos launchers, il ne le télécharge pas tout seul.
                bool runtime = d.InstallationPresente && File.Exists(Path.Combine(d.Installation, "outil", "D3D12", "D3D12Core.dll"));
                c.Add(new Constat(Gravite.Limite, "windows", "Windows : " + windows + " suffit, mais Windows 11 est conseillé" + s.Note("recommande", "windows_build") + ". "
                    + (runtime ? "Le Direct3D 12 récent de Microsoft dont l'outil a besoin sous Windows 10 est là (dossier D3D12 de l'outil)."
                               : "Sous Windows 10 l'outil a besoin du Direct3D 12 récent de Microsoft (D3D12 Agility SDK, dossier D3D12 à côté de victory.exe) : il n'y est pas, et d'après les auteurs de l'outil le jeu se ferme alors au démarrage. Rien n'est téléchargé tout seul : la commande « victory.exe get-d3d12 » va le chercher chez Microsoft (nuget.org, environ 22 Mo).")));
            }
            else c.Add(new Constat(Gravite.Bon, "windows", "Windows : " + windows + ", 64 bits."));

            // Processeur
            int coeursMin = (int)s.Nombre("minimum", "coeurs", 6), rapidesReco = (int)s.Nombre("recommande", "coeurs_rapides", 8);
            string coeurs = d.Coeurs + " cœurs" + (d.CoeursEconomes > 0 ? " (" + d.CoeursRapides + " rapides, " + d.CoeursEconomes + " économes)" : "") + ", " + d.Fils + " fils";
            if (!d.Avx2) c.Add(new Constat(Gravite.Bloque, "avx2", "Processeur : " + d.CpuNom + " n'a pas les instructions AVX2, dont l'outil ne peut pas se passer. Seul un autre processeur le corrige."));
            else if (d.Coeurs > 0 && d.Coeurs < coeursMin) c.Add(new Constat(Gravite.Bloque, "coeurs", "Processeur : " + d.CpuNom + ", " + coeurs + ". Il en faut au moins " + coeursMin + s.Note("minimum", "coeurs") + "."));
            else if (d.Coeurs > 0 && d.CoeursRapides < rapidesReco) c.Add(new Constat(Gravite.Limite, "coeurs", "Processeur : " + d.CpuNom + ", " + coeurs + ". C'est assez pour jouer ; " + rapidesReco + " cœurs rapides sont conseillés" + s.Note("recommande", "coeurs_rapides") + " : en ville, c'est le processeur qui limite les FPS."));
            else c.Add(new Constat(Gravite.Bon, "processeur", "Processeur : " + d.CpuNom + ", " + coeurs + ", AVX2 présent."));

            // Mémoire
            double ram = d.RamInstallee / go;
            double ramMin = s.Nombre("minimum", "ram_go", 16), ramReco = s.Nombre("recommande", "ram_go", 32);
            string ramTexte = ram.ToString("0", Texte.Fr) + " Go de RAM";
            if (ram > 0 && ram < ramMin * 0.95) c.Add(new Constat(Gravite.Bloque, "ram", "Mémoire : " + ramTexte + ". Il en faut au moins " + ramMin + " Go" + s.Note("minimum", "ram_go") + " : le jeu en réserve plus de 25."));
            else if (ram > 0 && ram < ramReco * 0.95) c.Add(new Constat(Gravite.Limite, "ram", "Mémoire : " + ramTexte + ". Le jeu tournera, avec des gels quand la mémoire manque ; " + ramReco + " Go sont conseillés" + s.Note("recommande", "ram_go") + ". Ferme le navigateur et les autres programmes avant de jouer."));
            else c.Add(new Constat(Gravite.Bon, "ram", "Mémoire : " + ramTexte + " (" + Texte.Go(d.RamLibre) + " libres en ce moment)."));

            // Carte graphique
            CarteGraphique carte = d.Choisie;
            double vramMin = s.Nombre("minimum", "vram_go", 8), vramReco = s.Nombre("recommande", "vram_go", 16);
            if (carte == null) c.Add(new Constat(Gravite.Bloque, "carte", "Carte graphique : aucune carte graphique n'a été trouvée par Windows."));
            else
            {
                double vram = carte.MemoireDediee / go;
                if (d.Outil.Disponible && d.Outil.CarteMemoireMo.HasValue && d.Outil.CarteMemoireMo.Value > 0) vram = d.Outil.CarteMemoireMo.Value / 1024.0;
                string texte = carte.Nom + ", " + (vram > 0 ? vram.ToString("0.#", Texte.Fr) + " Go de mémoire dédiée" : "mémoire dédiée inconnue");
                if (vram > 0 && vram < vramMin * 0.95) c.Add(new Constat(Gravite.Bloque, "vram", "Carte graphique : " + texte + ". Il en faut au moins " + vramMin + " Go" + s.Note("minimum", "vram_go") + "."));
                else if (vram > 0 && vram < vramReco * 0.95) c.Add(new Constat(Gravite.Limite, "vram", "Carte graphique : " + texte + ". C'est assez pour un préréglage plus léger ; " + vramReco + " Go sont conseillés pour la qualité maximale" + s.Note("recommande", "vram_go") + "."));
                else if (vram > 0) c.Add(new Constat(Gravite.Bon, "carte", "Carte graphique : " + texte + "."));
                else c.Add(new Constat(Gravite.NonVerifie, "vram", "Carte graphique : " + texte + "."));

                // Pilote
                string conseille = s.PiloteConseille(carte.Fabricant);
                double ageMax = s.Nombre("pilotes", "age_max_mois", 12);
                string pilote = "version " + carte.Pilote + (carte.PiloteDate.HasValue ? " du " + carte.PiloteDate.Value.ToString("dd/MM/yyyy", Texte.Fr) : "");
                string cible = conseille.Length > 0 ? "la version " + conseille : "le plus récent";
                bool ancien = false;
                if (conseille.Length > 0) ancien = ComparerPilotes(carte.Pilote, conseille) < 0;
                else if (carte.PiloteDate.HasValue) ancien = (DateTime.Now - carte.PiloteDate.Value).TotalDays > ageMax * 30.5;
                if (ancien) c.Add(new Constat(Gravite.Limite, "pilote", "Pilote graphique ancien : " + pilote + ". Pilote conseillé : " + cible + ", sur la page officielle de " + carte.NomFabricant + (carte.PagePilote.Length > 0 ? " (" + carte.PagePilote + ")" : "") + "."));
                else if (string.IsNullOrWhiteSpace(carte.Pilote)) c.Add(new Constat(Gravite.NonVerifie,"pilote","Version du pilote graphique non communiquée par Windows."));
                else c.Add(new Constat(Gravite.Bon, "pilote", "Pilote graphique : " + pilote + "."));
            }

            // DirectX 12 : seulement ce que l'outil dit lui-même.
            MaterielOutil o = d.Outil;
            if (!o.Disponible)
                c.Add(new Constat(Gravite.NonVerifie, "directx", "DirectX 12 (niveau, mesh shaders, DX12 Ultimate, Resizable BAR) : non vérifié avec cette version de l'outil."));
            else
            {
                string dx = "DirectX 12 : niveau " + (o.NiveauDx12.Length > 0 ? o.NiveauDx12 : "inconnu") + (o.ModeleShaders.Length > 0 ? ", shader model " + o.ModeleShaders : "");
                if (o.D3d12 == false) c.Add(new Constat(Gravite.Bloque, "directx", "DirectX 12 : la carte graphique ne l'ouvre pas. Mets le pilote à jour."));
                else if (o.MeshShaders == false) c.Add(new Constat(Gravite.Bloque, "mesh", dx + ", sans mesh shaders : le jeu ne peut pas s'afficher sur cette carte" + s.Note("minimum", "mesh_shaders") + "."));
                else if (o.MeshShaders == true) c.Add(new Constat(Gravite.Bon, "directx", dx + ", mesh shaders présents" + (o.Ultimate == true ? ", DX12 Ultimate : oui." : o.Ultimate == false ? ", DX12 Ultimate : non." : ".")));
                else c.Add(new Constat(Gravite.NonVerifie, "mesh", dx + " ; l'outil ne dit pas si la carte a les mesh shaders."));
                bool? rebar = o.ResizableBar ?? o.GpuUploadHeaps;
                if (rebar == true) c.Add(new Constat(Gravite.Bon, "rebar", "Resizable BAR : actif."));
                else if (rebar == false) c.Add(new Constat(Gravite.Limite, "rebar", "Resizable BAR : inactif. L'envoi des textures à la carte peut en être ralenti ; il s'active dans le BIOS de la carte mère (« Resizable BAR » et « Above 4G decoding »)."));
                else c.Add(new Constat(Gravite.NonVerifie, "rebar", "Resizable BAR : l'outil ne le dit pas."));
                foreach (BesoinOutil b in o.Besoins)
                {
                    // (La mémoire, la carte et DirectX 12 ont déjà leur ligne plus haut.)
                    if (b.Rempli != false || b.Quoi == "mesh_shaders" || b.Quoi == "ram" || b.Quoi == "vram" || b.Quoi == "d3d12") continue;
                    c.Add(new Constat(b.Bloquant ? Gravite.Bloque : Gravite.Limite, "besoin-" + b.Quoi, b.Texte.Length > 0 ? b.Texte : "L'outil signale un besoin non rempli : " + b.Quoi + "."));
                }
            }

            // DLSS : la carte, puis les fichiers de NVIDIA (lancé par nos launchers, l'outil ne les
            // télécharge pas tout seul ; il les cherche dans ses données et à côté de lui).
            if (carte != null)
            {
                bool carteRtx = carte.Fabricant == "nvidia" && carte.Nom.IndexOf("RTX", StringComparison.OrdinalIgnoreCase) >= 0;
                if (!carteRtx)
                    c.Add(new Constat(Gravite.Limite, "dlss", "DLSS : cette carte ne l'a pas (cartes NVIDIA RTX seulement). Le jeu calcule sa scène sans lui : préréglage Series S ou Très bas conseillé (Intermédiaire n'existe pas sur cette carte). FSR 3 et XeSS ne sont pas dans cette version de l'outil."));
                else if (d.InstallationPresente)
                {
                    string[] dossiers = { Path.Combine(Chemins.DonneesOutil, "nvidia-sdk", "Streamline", "bin", "x64"), Path.Combine(d.Installation, "outil", "nvidia-sdk", "Streamline", "bin", "x64"), Path.Combine(d.Installation, "outil") };
                    if (dossiers.Any(x => File.Exists(Path.Combine(x, "sl.interposer.dll"))))
                        c.Add(new Constat(Gravite.Bon, "dlss", "DLSS : carte NVIDIA RTX, fichiers de NVIDIA présents."));
                    else
                        c.Add(new Constat(Gravite.Limite, "dlss", "DLSS : les fichiers de NVIDIA (DLSS, génération d'images, Reflex) ne sont pas sur ce PC. Le jeu tournera sans DLSS, donc plus lentement, et rien n'est téléchargé tout seul. « Vérifier et réparer les fichiers » les remet si la source les a (dossier nvidia-sdk de l'outil) ; sinon refais la source sur le PC principal."));
                }
            }

            // Place libre
            double placeMin = s.Nombre("minimum", "espace_go", 215), placeReco = s.Nombre("recommande", "espace_go", 240);
            if (d.LibreInstallation >= 0 && d.InstallationPresente && File.Exists(Path.Combine(d.Installation, "outil", "hnh-vodka", "game-dir.txt")))
            {
                c.Add(new Constat(d.LibreInstallation < 10 * go ? Gravite.Limite : Gravite.Bon, "place", "Jeu déjà installé séparément. " + Texte.Taille(d.LibreInstallation) + " libres pour le cache et les sauvegardes GPT."));
            }
            else if (d.LibreInstallation >= 0)
            {
                double libre = d.LibreInstallation / go, installe = d.TailleInstallee / go;
                string texte = Texte.Taille(d.LibreInstallation) + " libres sur " + d.VolumeInstallation + (d.TailleInstallee > 0 ? ", " + Texte.Taille(d.TailleInstallee) + " déjà installés" : "");
                if (libre + installe < placeMin) c.Add(new Constat(Gravite.Bloque, "place", "Place sur le disque : " + texte + ". Il faut " + placeMin + " Go pour le jeu et l'outil" + s.Note("minimum", "espace_go") + " : il manque " + (placeMin - libre - installe).ToString("0", Texte.Fr) + " Go."));
                else if (libre + installe < placeReco) c.Add(new Constat(Gravite.Limite, "place", "Place sur le disque : " + texte + ". C'est juste : " + placeReco + " Go sont conseillés, pour le cache des shaders, les journaux et les mises à jour" + s.Note("recommande", "espace_go") + "."));
                else c.Add(new Constat(Gravite.Bon, "place", "Place sur le disque : " + texte + "."));
            }
            else c.Add(new Constat(Gravite.NonVerifie, "place", "Place sur le disque : Windows ne la donne pas pour " + d.VolumeInstallation + "."));
            if (d.LibreDonnees >= 0 && d.LibreDonnees < Installation.MargeShaders && !string.Equals(d.VolumeDonnees, d.VolumeInstallation, StringComparison.OrdinalIgnoreCase))
                c.Add(new Constat(Gravite.Limite, "place-cache", "Disque du cache : seulement " + Texte.Taille(d.LibreDonnees) + " libres sur " + d.VolumeDonnees + ", où l'outil range son cache de shaders (2 à 4 Go)."));

            // SSD ou disque dur
            if (d.Disque.EstDisqueDur)
                c.Add(new Constat(Gravite.Limite, "disque", "Disque du jeu : disque dur" + (d.Disque.Modele.Length > 0 ? " (" + d.Disque.Modele + ")" : "") + ". Les chargements seront longs et les textures arriveront en retard : un SSD est fortement conseillé" + s.Note("minimum", "ssd") + "."));
            else if (d.Disque.EstSsd && !d.Disque.Nvme && s.Nombre("recommande", "nvme", 1) != 0)
                c.Add(new Constat(Gravite.Limite, "disque", "Disque du jeu : " + d.Disque.Phrase + ". C'est suffisant ; un SSD NVMe est conseillé" + s.Note("recommande", "nvme") + " (chargements plus courts)."));
            else if (d.Disque.EstSsd) c.Add(new Constat(Gravite.Bon, "disque", "Disque du jeu : " + d.Disque.Phrase + "."));
            else c.Add(new Constat(Gravite.NonVerifie, "disque", "Disque du jeu : Windows ne dit pas si " + d.VolumeInstallation + " est un SSD ou un disque dur" + (d.Disque.Bus.Length > 0 ? " (" + d.Disque.Bus + ")" : "") + "."));

            // Prérequis
            if (d.DllManquantes.Count > 0) c.Add(new Constat(Gravite.Bloque, "dll", "Prérequis : " + d.PrerequisTexte + ". Le bouton « Réparer » les remet depuis la source."));
            else if (d.DllImportees.Count > 0) c.Add(new Constat(Gravite.Bon, "prerequis", "Prérequis : rien à installer, tout ce dont l'outil a besoin est là (à côté de lui ou dans Windows)."));

            // Préréglage conseillé
            string[] connus = ReglagesLanceur.Prereglages;
            if (o.Disponible && Array.IndexOf(connus, o.Prereglage) >= 0)
            {
                d.Prereglage = o.Prereglage;
                d.PrereglagePourquoi = o.PrereglagePourquoi.Length > 0 ? o.PrereglagePourquoi : "choisi par l'outil pour cette carte graphique.";
            }
            else
            {
                double vram = carte != null ? carte.MemoireDediee / go : 0;
                string selon = "d'après la mémoire de la carte graphique (" + vram.ToString("0.#", Texte.Fr) + " Go) et la RAM (" + ram.ToString("0", Texte.Fr) + " Go)";
                // (La règle de l'outil, hardware.rs, en Mo comme lui : Series X pour ce qui a été
                // mesuré, une carte de 16 Go et 32 Go de RAM.)
                double vramMo = vram * 1024, ramMo = ram * 1024;
                bool rtx = carte != null && carte.Nom.IndexOf("RTX", StringComparison.OrdinalIgnoreCase) >= 0;
                if (vramMo >= 15000 && ramMo >= 30000) d.Prereglage = "series-x";
                else if (vramMo >= 11500 && ramMo >= 30000 && rtx) d.Prereglage = "intermediaire";
                else if (vramMo >= 5500 && ramMo >= 15000) d.Prereglage = "series-s";
                else d.Prereglage = "tres-bas";
                d.PrereglagePourquoi = selon + ".";
            }
        }

        // Compare deux versions de pilote écrites avec des points (« 621.47 », « 32.0.15.6094 »).
        public static int ComparerPilotes(string a, string b)
        {
            string[] x = (a ?? "").Split('.'), y = (b ?? "").Split('.');
            for (int i = 0; i < Math.Max(x.Length, y.Length); i++)
            {
                long p = 0, q = 0;
                if (i < x.Length) long.TryParse(x[i], out p);
                if (i < y.Length) long.TryParse(y[i], out q);
                if (p != q) return p.CompareTo(q);
            }
            return 0;
        }
    }

    // Les DLL importées par un exécutable Windows (table des imports du format PE), lues sans le charger.
    sealed class ImportsPe
    {
        public readonly List<string> Dll = new List<string>();        // imports directs : sans eux le programme ne démarre pas
        public readonly List<string> Differees = new List<string>();  // chargées seulement au besoin
        public string Erreur;
        public bool Est64;

        public static ImportsPe Lire(string fichier)
        {
            var r = new ImportsPe();
            try
            {
                using (var f = new FileStream(fichier, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
                using (var b = new BinaryReader(f))
                {
                    if (f.Length < 0x40 || b.ReadUInt16() != 0x5A4D) { r.Erreur = "ce n'est pas un programme Windows"; return r; }
                    f.Seek(0x3C, SeekOrigin.Begin);
                    uint pe = b.ReadUInt32();
                    if (pe + 24 > f.Length) { r.Erreur = "en-tête tronqué"; return r; }
                    f.Seek(pe, SeekOrigin.Begin);
                    if (b.ReadUInt32() != 0x00004550) { r.Erreur = "signature PE absente"; return r; }
                    b.ReadUInt16();
                    int sections = b.ReadUInt16();
                    f.Seek(12, SeekOrigin.Current);
                    int tailleOptionnel = b.ReadUInt16();
                    b.ReadUInt16();
                    long optionnel = f.Position;
                    ushort magie = b.ReadUInt16();
                    r.Est64 = magie == 0x20B;
                    if (magie != 0x20B && magie != 0x10B) { r.Erreur = "format d'en-tête inconnu"; return r; }
                    long repertoires = optionnel + (r.Est64 ? 112 : 96);
                    f.Seek(optionnel + (r.Est64 ? 108 : 92), SeekOrigin.Begin);
                    uint nombre = b.ReadUInt32();
                    uint rvaImports = 0, rvaDifferes = 0;
                    if (nombre > 1) { f.Seek(repertoires + 8, SeekOrigin.Begin); rvaImports = b.ReadUInt32(); }
                    if (nombre > 13) { f.Seek(repertoires + 13 * 8, SeekOrigin.Begin); rvaDifferes = b.ReadUInt32(); }
                    f.Seek(optionnel + tailleOptionnel, SeekOrigin.Begin);
                    var table = new List<uint[]>();
                    for (int i = 0; i < sections; i++)
                    {
                        f.Seek(8, SeekOrigin.Current);
                        uint tailleVirtuelle = b.ReadUInt32(), adresse = b.ReadUInt32(), tailleBrute = b.ReadUInt32(), position = b.ReadUInt32();
                        f.Seek(16, SeekOrigin.Current);
                        table.Add(new[] { adresse, Math.Max(tailleVirtuelle, tailleBrute), position });
                    }
                    Func<uint, long> place = rva =>
                    {
                        foreach (uint[] s in table) if (rva >= s[0] && rva < s[0] + s[1]) return s[2] + (rva - s[0]);
                        return -1;
                    };
                    Func<uint, string> nom = rva =>
                    {
                        long p = place(rva);
                        if (p < 0 || p >= f.Length) return null;
                        f.Seek(p, SeekOrigin.Begin);
                        var sb = new StringBuilder();
                        int c;
                        while ((c = f.ReadByte()) > 0 && sb.Length < 260) sb.Append((char)c);
                        return sb.ToString();
                    };
                    if (rvaImports != 0)
                    {
                        long p = place(rvaImports);
                        for (int i = 0; p >= 0 && i < 2000; i++)
                        {
                            f.Seek(p + i * 20, SeekOrigin.Begin);
                            uint a = b.ReadUInt32(); b.ReadUInt32(); b.ReadUInt32();
                            uint rvaNom = b.ReadUInt32(), premier = b.ReadUInt32();
                            if (a == 0 && rvaNom == 0 && premier == 0) break;
                            string n = nom(rvaNom);
                            if (!string.IsNullOrEmpty(n) && !r.Dll.Contains(n, StringComparer.OrdinalIgnoreCase)) r.Dll.Add(n);
                        }
                    }
                    if (rvaDifferes != 0)
                    {
                        long p = place(rvaDifferes);
                        for (int i = 0; p >= 0 && i < 2000; i++)
                        {
                            f.Seek(p + i * 32, SeekOrigin.Begin);
                            b.ReadUInt32();
                            uint rvaNom = b.ReadUInt32();
                            if (rvaNom == 0) break;
                            string n = nom(rvaNom);
                            if (!string.IsNullOrEmpty(n) && !r.Differees.Contains(n, StringComparer.OrdinalIgnoreCase)) r.Differees.Add(n);
                        }
                    }
                }
            }
            catch (Exception e) { r.Erreur = e.Message; }
            return r;
        }

        // Windows cherche une DLL à côté du programme, puis dans son dossier System32. Les noms
        // « api-ms-win-… » et « ext-ms-… » ne sont pas des fichiers : Windows les résout lui-même.
        public static bool Trouvee(string dll, string dossierExe)
        {
            string bas = dll.ToLowerInvariant();
            if (bas.StartsWith("api-ms-", StringComparison.Ordinal) || bas.StartsWith("ext-ms-", StringComparison.Ordinal)) return true;
            try
            {
                if (File.Exists(Path.Combine(dossierExe, dll))) return true;
                if (File.Exists(Path.Combine(Environment.SystemDirectory, dll))) return true;
                if (File.Exists(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), dll))) return true;
            }
            catch { }
            return false;
        }
    }
}
