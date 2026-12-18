// HNH Launcher 1.6.0 : les runtimes de tiers pris à leur source officielle (plan 1.6.0, A.4 ; décision P5).
//
// Agility SDK (NuGet de Microsoft), DLSS (dépôt GitHub de NVIDIA) et FSR (dépôt GitHub d'AMD) ne sont jamais
// réhébergés dans nos releases : le manifeste signé les marque « source: officiel », avec l'adresse officielle,
// l'entrée de l'archive s'il y en a une, l'empreinte de l'archive et le signataire Authenticode attendu.
// Le launcher contrôle dans l'ordre : l'adresse (seulement les origines ci-dessous, en https), l'empreinte de
// l'archive, l'empreinte du fichier (la garantie principale, fixée dans le manifeste signé), puis la signature
// Authenticode et son signataire.
//
// Les adresses et les empreintes sont celles du get-runtimes.ps1 de VODKA 0.6.3 (lu, jamais exécuté) ; les tailles
// et les signataires sont lus sur les fichiers de outil\hnh-vodka\VODKA (13 déc. 2026, empreintes identiques).
// Rien n'est téléchargé à la compilation ni aux essais : les essais servent ces fichiers depuis un faux GitHub local.
//
// (1.7.0, mission du 14 déc., paragraphe 7) Une origine de plus : les releases GitHub de VODKA (skuza), d'où viennent ses
// fichiers officiels (vodka-win64.zip : son vodka.exe, ses shader-replace, ses textes), jamais réhébergés chez nous. VODKA ne
// signe pas ses programmes (Authenticode) : pour cette origine seulement, un programme est admis sans signataire ; la
// garantie est l'empreinte de l'archive et celle du fichier, fixées dans le manifeste signé (comme pour nos contenus).
using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text.RegularExpressions;
using System.Threading;

namespace Hnh
{
    // Une origine officielle : un préfixe d'adresse, l'éditeur et le signataire Authenticode de ses programmes.
    sealed class OrigineOfficielle
    {
        public string Prefixe;
        public string Editeur;
        public string Signataire;
    }

    // Un fichier connu d'un runtime officiel.
    sealed class FichierOfficiel
    {
        public string Paquet;          // « Agility SDK 1.620.2 »
        public string Dossier;         // le dossier du runtime dans VODKA (« D3D12 », « dlss », « fsr »)
        public string Nom;             // le nom du fichier dans ce dossier
        public string Url;             // le fichier lui-même, ou son archive
        public string Dans;            // l'entrée de l'archive (null : l'adresse donne le fichier)
        public string Sha256Archive;   // l'empreinte de l'archive (null : pas d'archive)
        public long TailleArchive;     // sa taille, si elle est connue (0 : pas encore mesurée ; la somme des entrées sert d'estimation)
        public string Sha256;
        public long Taille;
        public string Signataire;      // null : texte de licence, sans signature
    }

    static class SourcesOfficielles
    {
        public const string Depot = "depot";          // nos contenus : la release de notre dépôt GitHub
        public const string Officiel = "officiel";    // un runtime de tiers, pris à sa source officielle
        public const string Partage = "partage";      // tiré du jeu : avec le jeu (disque ou archive) ; jamais en ligne, jamais par une mise à jour

        public const string Microsoft = "Microsoft Corporation";
        public const string Nvidia = "NVIDIA Corporation";
        public const string Amd = "Advanced Micro Devices";

        // Une archive de runtime ne dépasse jamais cette taille (celle d'Agility : quelques dizaines de Mo, estimation).
        public const long TailleArchiveMax = 1L * 1024 * 1024 * 1024;

        const string Agility = "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg";
        const string Dlss = "https://github.com/NVIDIA/DLSS/raw/9981c6350dc58c0ce21f024fd65e31e851c31689/";
        const string Fsr = "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/raw/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX/";

        public static readonly OrigineOfficielle[] Origines =
        {
            new OrigineOfficielle { Prefixe = "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/", Editeur = "Microsoft (NuGet, Agility SDK)", Signataire = Microsoft },
            new OrigineOfficielle { Prefixe = "https://github.com/NVIDIA/DLSS/", Editeur = "NVIDIA (dépôt GitHub de DLSS)", Signataire = Nvidia },
            new OrigineOfficielle { Prefixe = "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/", Editeur = "AMD (dépôt GitHub de FidelityFX)", Signataire = Amd },
            new OrigineOfficielle { Prefixe = PrefixeVodka, Editeur = "VODKA (releases GitHub de son auteur)", Signataire = null }
        };

        // (1.7.0) Les releases officielles de VODKA : l'adresse de vodka-win64.zip commence ainsi.
        public const string PrefixeVodka = "https://github.com/skuza-oss/vodka/releases/download/";
        public static bool EstVodka(string url) { return url != null && url.StartsWith(PrefixeVodka, StringComparison.Ordinal); }

        // Les signataires qu'un manifeste peut demander (runtimes officiels, et runtime Visual C++ réhébergé).
        public static readonly string[] Signataires = { Microsoft, Nvidia, Amd };

        public static readonly FichierOfficiel[] Connus =
        {
            new FichierOfficiel { Paquet = "Agility SDK 1.620.2", Dossier = "D3D12", Nom = "D3D12Core.dll", Url = Agility, Dans = "build/native/bin/x64/D3D12Core.dll",
                Sha256Archive = "70489669c2bbeaf318b62d72b0ac3e753d521387bfc848c9763791c4e920bfcc", Sha256 = "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0", Taille = 4874024, Signataire = Microsoft },
            new FichierOfficiel { Paquet = "Agility SDK 1.620.2", Dossier = "D3D12", Nom = "LICENSE.txt", Url = Agility, Dans = "LICENSE.txt",
                Sha256Archive = "70489669c2bbeaf318b62d72b0ac3e753d521387bfc848c9763791c4e920bfcc", Sha256 = "c30b054818f141f016901bbb6260069bed3bdb0ee30bbad52f389258ec1a50af", Taille = 13152 },
            new FichierOfficiel { Paquet = "Agility SDK 1.620.2", Dossier = "D3D12", Nom = "LICENSE-CODE.txt", Url = Agility, Dans = "LICENSE-CODE.txt",
                Sha256Archive = "70489669c2bbeaf318b62d72b0ac3e753d521387bfc848c9763791c4e920bfcc", Sha256 = "903df5512f7d02609fed0c780a9b704f5a3eeb6e4d84ebe42a29845c81899a3c", Taille = 1093 },
            new FichierOfficiel { Paquet = "DLSS 310.9.16", Dossier = "dlss", Nom = "nvngx_dlss.dll", Url = Dlss + "lib/Windows_x86_64/rel/nvngx_dlss.dll",
                Sha256 = "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e", Taille = 58956912, Signataire = Nvidia },
            new FichierOfficiel { Paquet = "DLSS 310.9.16", Dossier = "dlss", Nom = "nvngx_dlssd.dll", Url = Dlss + "lib/Windows_x86_64/rel/nvngx_dlssd.dll",
                Sha256 = "b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee", Taille = 48343664, Signataire = Nvidia },
            new FichierOfficiel { Paquet = "DLSS 310.9.16", Dossier = "dlss", Nom = "LICENSE.txt", Url = Dlss + "LICENSE.txt",
                Sha256 = "d4216e39ebef5f9b50a6712ebb37beeb5379862a67733a9999c651f21592aaf0", Taille = 26620 },
            new FichierOfficiel { Paquet = "FidelityFX SDK 2.4.0", Dossier = "fsr", Nom = "amd_fidelityfx_loader_dx12.dll", Url = Fsr + "signedbin/amd_fidelityfx_loader_dx12.dll",
                Sha256 = "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb", Taille = 39184, Signataire = Amd },
            new FichierOfficiel { Paquet = "FidelityFX SDK 2.4.0", Dossier = "fsr", Nom = "amd_fidelityfx_upscaler_dx12.dll", Url = Fsr + "signedbin/amd_fidelityfx_upscaler_dx12.dll",
                Sha256 = "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace", Taille = 57664272, Signataire = Amd },
            new FichierOfficiel { Paquet = "FidelityFX SDK 2.4.0", Dossier = "fsr", Nom = "amd_fidelityfx_framegeneration_dx12.dll", Url = Fsr + "signedbin/amd_fidelityfx_framegeneration_dx12.dll",
                Sha256 = "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6", Taille = 29679376, Signataire = Amd },
            new FichierOfficiel { Paquet = "FidelityFX SDK 2.4.0", Dossier = "fsr", Nom = "LICENSE.md", Url = Fsr + "docs/license.md",
                Sha256 = "32357259b965d6a8001e9e508ba60eda6034027c5923a7d226ffbaff813c2bfb", Taille = 65770 }
        };

        public static FichierOfficiel ParSha(string sha256)
        {
            if (sha256 == null) return null;
            string s = sha256.ToLowerInvariant();
            return Connus.FirstOrDefault(f => f.Sha256 == s);
        }

        public static bool SourceConnue(string s) { return s == Depot || s == Officiel || s == Partage; }

        public static OrigineOfficielle Origine(string url)
        {
            if (url == null) return null;
            return Origines.FirstOrDefault(o => url.StartsWith(o.Prefixe, StringComparison.Ordinal));
        }

        static readonly Regex formeEntree = new Regex(@"^[A-Za-z0-9_][A-Za-z0-9._-]{0,99}(/[A-Za-z0-9_][A-Za-z0-9._-]{0,99}){0,15}\z", RegexOptions.CultureInvariant);

        // « build/native/bin/x64/D3D12Core.dll » : un chemin relatif d'archive, sans « .. » ni barre oblique inverse.
        public static bool EntreeLisible(string dans) { return dans != null && dans.Length <= 400 && formeEntree.IsMatch(dans) && dans.Split('/').All(m => m != "." && m != ".."); }

        // Un fichier exécutable par Windows : il doit porter une signature Authenticode attendue.
        public static bool EstUnProgramme(string chemin)
        {
            string e = Path.GetExtension(chemin ?? "").ToLowerInvariant();
            return e == ".dll" || e == ".exe" || e == ".sys" || e == ".ocx" || e == ".cpl" || e == ".scr";
        }

        // null si ces champs d'une entrée « officiel » du manifeste sont acceptables ; sinon la raison.
        public static string Refus(string chemin, string url, string dans, string sha256Archive, string signataire)
        {
            Uri u;
            if (string.IsNullOrEmpty(url) || !Uri.TryCreate(url, UriKind.Absolute, out u)) return "adresse officielle absente ou illisible";
            if (u.Scheme != Uri.UriSchemeHttps || !u.IsDefaultPort || u.UserInfo.Length > 0 || u.Query.Length > 0 || u.Fragment.Length > 0) return "adresse officielle refusée (https seulement, sans identifiants ni paramètres)";
            OrigineOfficielle o = Origine(url);
            if (o == null) return "adresse hors des sources officielles connues (NuGet de Microsoft, dépôts GitHub de NVIDIA et d'AMD, releases de VODKA)";
            if (url.IndexOf("/../", StringComparison.Ordinal) >= 0 || url.IndexOf("/./", StringComparison.Ordinal) >= 0 || url.IndexOf('\\') >= 0 || url.IndexOf('%') >= 0) return "adresse officielle refusée (chemin relatif ou caractère encodé)";
            if ((dans == null) != (sha256Archive == null)) return "« dans » et « sha256_archive » vont ensemble";
            if (dans != null && !EntreeLisible(dans)) return "entrée d'archive illisible : « " + dans + " »";
            if (sha256Archive != null && (!Manifeste.ShaValide(sha256Archive) || sha256Archive != sha256Archive.ToLowerInvariant())) return "empreinte d'archive illisible";
            if (signataire != null && o.Signataire == null) return "signataire « " + signataire + " » demandé, mais " + o.Editeur + " ne signe pas ses programmes";
            if (signataire != null && signataire != o.Signataire) return "signataire « " + signataire + " » au lieu de « " + o.Signataire + " » pour " + o.Editeur;
            // (1.7.0) Sauf pour VODKA, qui ne signe pas : son archive et ses fichiers sont tenus par leurs empreintes.
            if (signataire == null && o.Signataire != null && EstUnProgramme(chemin)) return "programme d'une source officielle sans signataire Authenticode attendu";
            if (o.Signataire == null && (dans == null || sha256Archive == null)) return "un fichier de " + o.Editeur + " vient de son archive officielle (« dans » et « sha256_archive »)";
            return null;
        }

        // ---------- Le téléchargement ----------

        // Le fichier (ou l'archive) à cette adresse officielle, lu à partir de « position ». Les redirections sont
        // suivies à la main, seulement vers GitHub, son stockage et NuGet, en https (Http.Refus) ; aucun jeton.
        public static Stream Ouvrir(string url, long position, CancellationToken arret, int delaiMs = Http.DelaiMs)
        {
            if (Origine(url) == null && !EssaiPermis(url)) throw new RefusHttp(0, "adresse hors des sources officielles : " + url);
            Uri u = new Uri(url);
            ReponseHttp r = Http.Suivre(u, new DemandeHttp { Accept = "application/octet-stream", Position = position, DelaiMs = delaiMs }, arret);
            if (r.Statut == 404) { r.Dispose(); throw new RefusHttp(404, "la source officielle n'a pas ce fichier (404) : " + url); }
            return Http.Contenu(r, position, Path.GetFileName(u.AbsolutePath));
        }

        // (Essais : le faux GitHub local remplace les origines officielles, seulement dans un dossier d'essai.)
        public static Func<string, string> AdresseEssai;
        static bool EssaiPermis(string url)
        {
            Uri u;
            return Http.BoucleLocale && Uri.TryCreate(url, UriKind.Absolute, out u) && u.IsLoopback;
        }

        // L'adresse vraiment demandée : l'officielle, ou (essais seulement) celle du faux GitHub.
        public static string Adresse(string url)
        {
            Func<string, string> e = AdresseEssai;
            if (e != null && Http.BoucleLocale) return e(url) ?? url;
            return url;
        }

        // Sort l'entrée « dans » de l'archive (un zip : .nupkg) vers « sortie » : seulement cette entrée, jamais un
        // chemin choisi par l'archive ; au plus « taille » octets (sinon : archive non conforme).
        public static void Extraire(string archive, string dans, string sortie, long taille, CancellationToken arret)
        {
            if (!EntreeLisible(dans)) throw new InvalidDataException("entrée d'archive illisible");
            using (ZipArchive z = ZipFile.OpenRead(archive))
            {
                ZipArchiveEntry e = z.GetEntry(dans);
                if (e == null) throw new InvalidDataException("l'archive n'a pas l'entrée « " + dans + " »");
                if (e.Length != taille) throw new InvalidDataException("l'entrée « " + dans + " » de l'archive n'a pas la taille attendue (" + e.Length + " au lieu de " + taille + ")");
                using (Stream s = e.Open())
                using (var f = new FileStream(sortie, FileMode.Create, FileAccess.Write, FileShare.None, 1 << 16))
                {
                    byte[] t = new byte[1 << 16];
                    long total = 0;
                    int n;
                    while ((n = s.Read(t, 0, t.Length)) > 0)
                    {
                        arret.ThrowIfCancellationRequested();
                        total += n;
                        if (total > taille) throw new InvalidDataException("l'entrée « " + dans + " » de l'archive est plus longue qu'annoncé");
                        f.Write(t, 0, n);
                    }
                    if (total != taille) throw new InvalidDataException("l'entrée « " + dans + " » de l'archive est incomplète");
                    f.Flush(true);
                }
            }
        }
    }
}
