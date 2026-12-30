// HNH Launcher 1.7.1 : la config de ce PC (GROSSE, MOYENNE, BASSE) et ses préréglages, passés au jeu.
//  - La carte : DXGI, comme VODKA (launcher\src-tauri\src\pcsetup.rs, facts ; crates\larp-gpu\src\host.rs, select_device et
//    adapter_memory) : la première carte matérielle dans l'ordre « haute performance » de Windows (IDXGIFactory6), sinon
//    celle qui a le plus de mémoire dédiée (IDXGIFactory1). Sa mémoire dédiée (DedicatedVideoMemory) est celle que lit VODKA.
//  - La RAM : GlobalMemoryStatusEx, ullTotalPhys (Diagnostic.RamUtilisable), comme VODKA (pcsetup.rs).
//  - Les règles (journal\atelier\plan\configs.md, paragraphe 4 ; la première qui colle gagne) :
//      sous la BASSE : carte de moins de 11 Gio (VODKA prend seul la Series S ; le joueur de ce PC choisit son image) ;
//      GROSSE  : carte de 15 Gio ou plus, d'indice 85 ou plus, et 30 Gio de RAM ou plus : 2K natif (DLAA) ;
//      BASSE   : 20 Gio de RAM ou moins, ou carte d'indice sous 65 : 2K DLSS Équilibré ;
//      MOYENNE : le reste : 2K DLSS Qualité.
//    Le processeur est montré, jamais compté (configs.md : aucun seuil sur un nom de processeur).
//  - Les préréglages (journal\atelier\chantiers\K4.md, paragraphes 2 et 3, la source de vérité), passés par -Reglages :
//      « carte 12 Go » : mémoire dédiée de 11 Gio ou plus et de moins de 15 Gio : LARP_ALIAS_SHARE=1, LARP_TEX_BLOCK_MB=32,
//      LARP_CARD_HEAP_MB=64 ;
//      « PC 16 Go » : RAM de 20 Gio ou moins : LARP_ARENA_KEEP=64.
//    Rien d'autre : ni LARP_HNH_BUDGET_CARTE_MB (la simulation), ni LARP_KEPT_MIPS_MB (le repli de K4), ni ce que K4 laisse
//    vide sur la BASSE (LARP_INFLATE_CACHE_MB, LARP_DSTORAGE_WORKERS, LARP_PIPELINE_WORKERS, LARP_PRELOAD_NO_DEPTH,
//    LARP_HOST_RAM_FLOOR_MB, LARP_KEEP_GRAPHICS_PIPELINES, LARP_PIPELINE_RECOVERY, LARP_DRIVER_CACHE_TRIM).
//  - Où : HNH build (pas « VODKA », tel que son auteur le publie), sur un autre PC que celui du banc, tant que « Revenir aux
//    réglages d'origine » n'est pas choisi (EtatVodka.Prereglages). L'image de la config est posée une fois par config
//    détectée (PoserImage) ; ensuite, l'image reste le choix du joueur, à chaque partie.
//  - Ce PC (celui du banc : RTX 5080, 32 Go) reste en GROSSE, sans rien changer : ni variable, ni image, ni hnh-pc.ini.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;

namespace Hnh
{
    sealed class ConfigPc
    {
        public const string Grosse = "grosse", Moyenne = "moyenne", Basse = "basse", SousBasse = "sous-basse", Inconnue = "inconnue";
        public const long Gio = 1L << 30;
        // Les seuils de configs.md (paragraphe 4) et de K4.md (paragraphes 2 et 3), en Gio (2^30 octets).
        public const long CarteMin = 11 * Gio, CarteGrosse = 15 * Gio, RamGrosse = 30 * Gio, Ram16Go = 20 * Gio;
        public const int IndiceGrosse = 85, IndiceBasse = 65;

        public static readonly string[] VariablesCarte12Go = { "LARP_ALIAS_SHARE=1", "LARP_TEX_BLOCK_MB=32", "LARP_CARD_HEAP_MB=64" };
        public static readonly string[] VariablesPc16Go = { "LARP_ARENA_KEEP=64" };

        public string Niveau = Inconnue;
        public string Carte = "";            // son nom (DXGI, sinon Windows)
        public long MemoireCarte;            // octets ; 0 : inconnue
        public string OrigineMemoire = "";   // « DirectX » ou « Windows »
        public long Ram;                     // octets (ullTotalPhys) ; 0 : inconnue
        public int? Indice;                  // RTX 5080 = 100 ; null : carte absente de la table
        public string Processeur = "";       // montré seulement
        public bool Carte12Go, Pc16Go;
        public string Pourquoi = "";         // la règle qui a choisi
        public readonly List<string> Variables = new List<string>();

        public bool Connue { get { return Niveau == Grosse || Niveau == Moyenne || Niveau == Basse; } }
        // L'image de la config (« » : aucune, le joueur de ce PC choisit).
        public string CleImage { get { return Niveau == Grosse ? "1440n" : Niveau == Moyenne ? "1440" : Niveau == Basse ? ImageVodka.CleEquilibre : ""; } }
        public ImageVodka Image { get { return ImageVodka.De(CleImage); } }
        public string ModeRam { get { return Pc16Go ? "16go" : "normal"; } }
        // Ce que reglages.json retient quand l'image de la config a été posée (une fois par config).
        public string Marque { get { return Niveau + ":" + CleImage; } }

        public string NomNiveau
        {
            get { return Niveau == Grosse ? "GROSSE" : Niveau == Moyenne ? "MOYENNE" : Niveau == Basse ? "BASSE" : Niveau == SousBasse ? "sous la BASSE" : "inconnue"; }
        }

        public List<string> NomsPrereglages()
        {
            var l = new List<string>();
            if (Carte12Go) l.Add("« carte 12 Go »");
            if (Pc16Go) l.Add("« PC 16 Go »");
            return l;
        }

        // Le matériel en une ligne : « NVIDIA GeForce RTX 5070, 11,9 Go (DirectX), indice 72 (estimation, RTX 5080 = 100) ;
        // 31,8 Go de RAM ».
        public string Materiel()
        {
            string carte = (Carte.Length > 0 ? Carte : "carte graphique") + ", " + (MemoireCarte > 0 ? Texte.Go(MemoireCarte) + (OrigineMemoire.Length > 0 ? " (" + OrigineMemoire + ")" : "") : "mémoire inconnue")
                + (Indice.HasValue ? ", indice " + Indice.Value.ToString(CultureInfo.InvariantCulture) + " (estimation, RTX 5080 = 100)" : ", indice inconnu");
            return carte + " ; " + (Ram > 0 ? Texte.Go(Ram) + " de RAM" : "RAM inconnue");
        }

        // La phrase de la config : « MOYENNE, 2K DLSS Qualité : ni GROSSE (...), ni BASSE. »
        public string Phrase()
        {
            ImageVodka i = Image;
            return NomNiveau + (i != null ? ", " + Langue.F(i.Nom) : "") + " : " + Pourquoi + ".";
        }

        // ---------- La détection ----------

        // D'après un diagnostic : la carte de DXGI (Diagnostic.CarteDx), sinon celle que dit l'ancien outil (DirectX aussi),
        // sinon celle de Windows (le registre) ; la RAM totale vue par Windows (ullTotalPhys), sinon la RAM installée.
        public static ConfigPc De(Diagnostic d)
        {
            if (d == null) return Classer("", 0, "", 0);
            string nom = "", origine = "";
            long mem = 0;
            if (d.CarteDx != null && d.CarteDx.Memoire > 0) { nom = d.CarteDx.Nom; mem = d.CarteDx.Memoire; origine = "DirectX"; }
            else if (d.Outil != null && d.Outil.Disponible && d.Outil.CarteMemoireMo.HasValue && d.Outil.CarteMemoireMo.Value > 0)
            {
                nom = d.Choisie != null ? d.Choisie.Nom : "";
                mem = d.Outil.CarteMemoireMo.Value * 1048576L;
                origine = "DirectX";
            }
            else if (d.Choisie != null) { nom = d.Choisie.Nom; mem = d.Choisie.MemoireDediee; origine = mem > 0 ? "Windows" : ""; }
            if (nom.Length == 0 && d.Choisie != null) nom = d.Choisie.Nom ?? "";
            long ram = d.RamUtilisable > 0 ? d.RamUtilisable : d.RamInstallee;
            string cpu = d.CpuNom ?? "";
            if (d.CoeursRapides > 0 || d.CoeursEconomes > 0) cpu += (cpu.Length > 0 ? " " : "") + "(" + d.CoeursRapides + " cœurs rapides, " + d.CoeursEconomes + " économes)";
            else if (d.Coeurs > 0) cpu += (cpu.Length > 0 ? " " : "") + "(" + d.Coeurs + " cœurs)";
            return Classer(nom, mem, origine, ram, cpu);
        }

        public static ConfigPc Classer(string carte, long memoireCarte, string origine, long ram, string processeur = "")
        {
            var c = new ConfigPc
            {
                Carte = (carte ?? "").Trim(), MemoireCarte = Math.Max(0, memoireCarte), OrigineMemoire = origine ?? "",
                Ram = Math.Max(0, ram), Processeur = (processeur ?? "").Trim()
            };
            c.Indice = IndiceDe(c.Carte);
            bool carteLue = c.MemoireCarte > 0, ramLue = c.Ram > 0;
            c.Carte12Go = carteLue && c.MemoireCarte >= CarteMin && c.MemoireCarte < CarteGrosse;
            c.Pc16Go = ramLue && c.Ram <= Ram16Go;
            if (carteLue && c.MemoireCarte < CarteMin)
            {
                c.Niveau = SousBasse;
                c.Pourquoi = "carte de moins de 11 Go : VODKA y prend seul le profil Series S (une image moins fine), et l'image se choisit sur ce PC";
            }
            else if (!ramLue)
            {
                c.Niveau = Inconnue;
                c.Pourquoi = "la RAM de ce PC n'a pas pu être lue : rien n'est choisi";
            }
            else if (carteLue && c.MemoireCarte >= CarteGrosse && c.Indice.HasValue && c.Indice.Value >= IndiceGrosse && c.Ram >= RamGrosse)
            {
                c.Niveau = Grosse;
                c.Pourquoi = "carte de 15 Go ou plus, d'indice 85 ou plus, et 30 Go de RAM ou plus";
            }
            else if (c.Pc16Go || (c.Indice.HasValue && c.Indice.Value < IndiceBasse))
            {
                c.Niveau = Basse;
                c.Pourquoi = c.Pc16Go && c.Indice.HasValue && c.Indice.Value < IndiceBasse ? "20 Go de RAM ou moins, et carte d'indice sous 65"
                    : c.Pc16Go ? "20 Go de RAM ou moins" : "carte d'indice sous 65";
            }
            else if (!carteLue && !c.Indice.HasValue)
            {
                c.Niveau = Inconnue;
                c.Pourquoi = "la carte graphique de ce PC n'a pas pu être lue : rien n'est choisi";
            }
            else
            {
                c.Niveau = Moyenne;
                var manque = new List<string>();
                if (!carteLue || c.MemoireCarte < CarteGrosse) manque.Add("carte de moins de 15 Go");
                if (!c.Indice.HasValue) manque.Add("carte hors de la table des indices, classée par sa mémoire");
                else if (c.Indice.Value < IndiceGrosse) manque.Add("indice de 65 à 84");
                if (c.Ram < RamGrosse) manque.Add("moins de 30 Go de RAM");
                c.Pourquoi = "ni GROSSE (" + string.Join(", ", manque) + "), ni BASSE (plus de 20 Go de RAM" + (c.Indice.HasValue ? ", indice de 65 ou plus" : "") + ")";
            }
            if (c.Carte12Go) c.Variables.AddRange(VariablesCarte12Go);
            if (c.Pc16Go) c.Variables.AddRange(VariablesPc16Go);
            return c;
        }

        // L'indice de puissance de la carte (RTX 5080 = 100, bancs publics en 1440p). Lus dans configs.md (paragraphes 1.2 et
        // 4) : RTX 5080 100 ; RTX 5070 70 à 75 (72 retenu) ; RTX 4070 57 à 63 (60 retenu) ; RTX 5070 Ti 87 (la 5080 fait
        // +15 %) ; configs.md range aussi les RTX 4080, 4090 et 5090 à 85 ou plus. Les autres : estimation, par la même
        // méthode (l'ordre des bancs publics en 1440p), à lire comme des repères. Une carte absente de la table, ou de
        // portable, est classée par sa mémoire seule.
        static readonly Dictionary<string, int> Indices = new Dictionary<string, int>
        {
            { "5090", 150 }, { "5080", 100 }, { "5070 TI", 87 }, { "5070", 72 }, { "5060 TI", 49 }, { "5060", 42 },
            { "4090", 123 }, { "4080 SUPER", 94 }, { "4080", 92 }, { "4070 TI SUPER", 81 }, { "4070 TI", 74 }, { "4070 SUPER", 67 }, { "4070", 60 },
            { "4060 TI", 45 }, { "4060", 37 },
            { "3090 TI", 74 }, { "3090", 66 }, { "3080 TI", 64 }, { "3080", 60 }, { "3070 TI", 49 }, { "3070", 45 }, { "3060 TI", 40 }, { "3060", 31 },
        };

        static readonly Regex ModeleRtx = new Regex(@"\bRTX\s*(\d{4})(\s*TI)?(\s*SUPER)?\b", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);

        public static int? IndiceDe(string carte)
        {
            string n = (carte ?? "").ToUpperInvariant();
            if (n.Length == 0 || n.Contains("LAPTOP") || n.Contains("MOBILE") || n.Contains("MAX-Q")) return null;
            Match m = ModeleRtx.Match(n);
            if (!m.Success) return null;
            string cle = m.Groups[1].Value + (m.Groups[2].Success ? " TI" : "") + (m.Groups[3].Success ? " SUPER" : "");
            int i;
            if (Indices.TryGetValue(cle, out i)) return i;
            // (« 4070 Ti SUPER » sans sa ligne : celle du « 4070 Ti » ; jamais celle d'un autre numéro.)
            if (m.Groups[3].Success && Indices.TryGetValue(m.Groups[1].Value + (m.Groups[2].Success ? " TI" : ""), out i)) return i;
            return null;
        }

        // ---------- L'image de la config, posée une fois ----------

        // Les trois lignes d'image d'un settings.ini : « resolution|upscaler|upscaler_mode » (« » : pas de fichier).
        public static string LignesImage(IniVodka ini)
        {
            if (ini == null || !ini.Existe) return "";
            return (ini.Valeur("resolution") ?? "") + "|" + (ini.Valeur("upscaler") ?? "") + "|" + (ini.Valeur("upscaler_mode") ?? "");
        }

        // Remet les lignes notées par LignesImage (une valeur vide n'est pas écrite : la ligne en service reste) ; « » :
        // l'image de départ (2K DLSS Qualité), celle d'un settings.ini que le launcher fait sans config.
        public static ImageVodka RemettreLignes(IniVodka ini, string lignes)
        {
            if (string.IsNullOrEmpty(lignes)) { ImageVodka i = ImageVodka.De(ImageVodka.ParDefaut); ini.PoserImage(i); return i; }
            string[] t = lignes.Split('|');
            string[] cles = { "resolution", "upscaler", "upscaler_mode" };
            for (int k = 0; k < cles.Length && k < t.Length; k++)
                if (t[k].Trim().Length > 0) ini.Poser(cles[k], t[k].Trim());
            return ini.Image();
        }

        // Au lancement, sans banc : l'image de la config, posée une seule fois par config détectée (sa marque dans
        // reglages.json). Au premier lancement d'un PC neuf (settings.ini absent : toujours), ou au premier lancement de la
        // 1.7.1 sur un PC qui joue déjà. Jamais sur le PC du banc, ni après « Revenir aux réglages d'origine », ni pour une
        // config sans image (sous la BASSE, inconnue), ni par-dessus une image choisie à la main depuis (sa marque est alors
        // déjà là). Les lignes d'avant sont notées, pour le retour. Rend la phrase du résumé (null : rien de posé) ; « rg »
        // est à enregistrer ensuite.
        public static string PoserImage(IniVodka ini, ConfigPc c, ReglagesAppli rg, bool pcDuBanc)
        {
            if (ini == null || ini.Erreur.Length > 0 || c == null || rg == null || pcDuBanc || !rg.ConfigAuto) return null;
            ImageVodka cible = c.Image;
            if (cible == null || ini.Existe) return null;
            rg.ConfigImagePosee = c.Marque;
            if (ini.Existe && ini.Image() == cible) return null;
            rg.ImageAvantConfig = LignesImage(ini);
            ini.PoserImage(cible);
            ini.Ecrire();
            return "image " + cible.Nom + ", conseillée pour ce PC (config " + c.NomNiveau + ") ; « Image », carte « Ce PC », la remet comme avant";
        }
    }

    // La carte graphique que DXGI donne en premier, comme VODKA la choisit (voir l'en-tête). Des appels COM par la table de
    // fonctions de chaque objet : IDXGIFactory1 (CreateDXGIFactory1), IDXGIFactory6 (QueryInterface), IDXGIAdapter1. Rien
    // n'est créé sur la carte (ni appareil D3D12, ni mémoire) ; chaque objet est rendu.
    static class Dxgi
    {
        public sealed class Carte
        {
            public string Nom = "";
            public uint Fabricant, Modele;       // VendorId, DeviceId (0x10DE : NVIDIA)
            public long Memoire;                 // DedicatedVideoMemory, en octets
            public string Ordre = "";            // « haute performance » (IDXGIFactory6) ou « mémoire » (IDXGIFactory1)
        }

        [DllImport("dxgi.dll", ExactSpelling = true)]
        static extern int CreateDXGIFactory1([In] ref Guid riid, out IntPtr ppFactory);

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct DESC1
        {
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Description;
            public uint VendorId, DeviceId, SubSysId, Revision;
            public UIntPtr DedicatedVideoMemory, DedicatedSystemMemory, SharedSystemMemory;
            public uint LuidBas;
            public int LuidHaut;
            public uint Flags;
        }

        [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int FnQueryInterface(IntPtr self, ref Guid riid, out IntPtr objet);
        [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate uint FnRelease(IntPtr self);
        [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int FnEnumAdapters1(IntPtr self, uint index, out IntPtr carte);
        [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int FnEnumAdapterByGpuPreference(IntPtr self, uint index, int preference, ref Guid riid, out IntPtr carte);
        [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int FnGetDesc1(IntPtr self, out DESC1 desc);

        // Les places dans la table de fonctions (dxgi.h, dxgi1_6.h) : IUnknown 0 à 2 ; IDXGIObject 3 à 6 ; IDXGIFactory 7 à 11 ;
        // IDXGIFactory1 12 (EnumAdapters1) et 13 ; IDXGIFactory2 14 à 24 ; IDXGIFactory3 25 ; IDXGIFactory4 26 et 27 ;
        // IDXGIFactory5 28 ; IDXGIFactory6 29 (EnumAdapterByGpuPreference). IDXGIAdapter 7 à 9 ; IDXGIAdapter1 10 (GetDesc1).
        const int PlaceQueryInterface = 0, PlaceRelease = 2, PlaceEnumAdapters1 = 12, PlaceEnumAdapterByGpuPreference = 29, PlaceGetDesc1 = 10;
        const int HautePerformance = 2;          // DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE
        const uint Logicielle = 2;               // DXGI_ADAPTER_FLAG_SOFTWARE
        static readonly Guid IidFactory1 = new Guid("770aae78-f26f-4dba-a829-253c83d1b387");
        static readonly Guid IidFactory6 = new Guid("c1b6694f-ff09-44a9-b03c-77900a0a1d17");
        static readonly Guid IidAdapter1 = new Guid("29038f61-3839-4626-91fd-086879011a05");

        static T Fonction<T>(IntPtr objet, int place)
        {
            IntPtr table = Marshal.ReadIntPtr(objet);
            return Marshal.GetDelegateForFunctionPointer<T>(Marshal.ReadIntPtr(table, place * IntPtr.Size));
        }

        static void Rendre(IntPtr objet)
        {
            if (objet != IntPtr.Zero) Fonction<FnRelease>(objet, PlaceRelease)(objet);
        }

        // null : pas de DXGI, ou aucune carte matérielle.
        public static Carte Lire() { return Cartes().FirstOrDefault(); }

        // R8 essaie aussi les cartes suivantes si la première est intégrée.
        internal static Carte[] Cartes()
        {
            Guid iid1 = IidFactory1, iid6 = IidFactory6, iidCarte = IidAdapter1;
            IntPtr f1 = IntPtr.Zero, f6 = IntPtr.Zero;
            var cartes = new List<Carte>();
            bool parPreference = false;
            try
            {
                if (CreateDXGIFactory1(ref iid1, out f1) < 0 || f1 == IntPtr.Zero) return new Carte[0];
                if (Fonction<FnQueryInterface>(f1, PlaceQueryInterface)(f1, ref iid6, out f6) < 0) f6 = IntPtr.Zero;
                parPreference = f6 != IntPtr.Zero;
                for (uint i = 0; i < 16; i++)
                {
                    IntPtr a = IntPtr.Zero;
                    int hr = parPreference
                        ? Fonction<FnEnumAdapterByGpuPreference>(f6, PlaceEnumAdapterByGpuPreference)(f6, i, HautePerformance, ref iidCarte, out a)
                        : Fonction<FnEnumAdapters1>(f1, PlaceEnumAdapters1)(f1, i, out a);
                    if (hr < 0 || a == IntPtr.Zero)
                    {
                        if (cartes.Count == 0 && parPreference)
                        {
                            parPreference = false;
                            i = 0;
                            hr = Fonction<FnEnumAdapters1>(f1, PlaceEnumAdapters1)(f1, i, out a);
                        }
                        if (hr < 0 || a == IntPtr.Zero) break;
                    }
                    try
                    {
                        DESC1 d;
                        if (Fonction<FnGetDesc1>(a, PlaceGetDesc1)(a, out d) < 0) continue;
                        if ((d.Flags & Logicielle) != 0) continue;
                        if (d.VendorId == 0x1414 && d.DeviceId == 0x8c) continue;       // le rendu logiciel de Microsoft
                        long memoire = (long)d.DedicatedVideoMemory.ToUInt64();
                        // (Un écran virtuel, Parsec ou bureau à distance, n'a pas de mémoire : ce n'est pas une carte pour le jeu.)
                        if (memoire <= 0 && d.VendorId != 0x10de && d.VendorId != 0x1002 && d.VendorId != 0x8086) continue;
                        cartes.Add(new Carte { Nom = (d.Description ?? "").Trim(), Fabricant = d.VendorId, Modele = d.DeviceId, Memoire = memoire, Ordre = parPreference ? "haute performance" : "mémoire" });
                    }
                    finally { Rendre(a); }
                }
            }
            finally
            {
                Rendre(f6);
                Rendre(f1);
            }
            return parPreference ? cartes.ToArray() : cartes.OrderByDescending(c => c.Memoire).ToArray();
        }
    }
}
