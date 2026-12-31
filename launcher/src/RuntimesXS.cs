// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.IO;
using System.Linq;
using System.Threading;

namespace Hnh {
    // Les DLL des constructeurs restent chez leurs éditeurs. Le lanceur autonome
    // utilise les mêmes tailles, empreintes, signatures et redirections que HNH GPT.
    internal static class RuntimesXS {
        static readonly FichierOfficiel Core = SourcesOfficielles.Connus.Single(f =>
            f.Dossier == "D3D12" && f.Nom == "D3D12Core.dll");

        static string Chemin(string bin, FichierOfficiel f) {
            return Path.Combine(bin, f.Dossier, f.Nom);
        }

        // Lecture seule. On ne consulte ni le réseau ni le magasin de certificats
        // pour peindre la page du launcher.
        internal static bool Pret(string bin) {
            return !String.IsNullOrWhiteSpace(bin) && Conforme(Chemin(bin, Core), Core);
        }

        internal static bool OptionPrete(string bin, string dossier) {
            if (String.IsNullOrWhiteSpace(bin) || (dossier != "dlss" && dossier != "fsr")) return false;
            var dll = SourcesOfficielles.Connus.Where(f => f.Dossier == dossier && f.Signataire != null).ToArray();
            return dll.Length != 0 && dll.All(f => Conforme(Chemin(bin, f), f));
        }

        // L'interface peut se redessiner à chaque étape de connexion. Le plan du
        // processus, lui, revalide les DLL par SHA-256 avant chaque lancement.
        static readonly Dictionary<string,string> cacheVue = new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
        internal static bool OptionVue(string bin,string option) {
            if(String.IsNullOrWhiteSpace(bin)||(option!="dlss"&&option!="fsr"))return false;
            try {
                string cle=Path.Combine(bin,option);
                var fichiers=SourcesOfficielles.Connus.Where(f=>f.Dossier==option&&f.Signataire!=null)
                    .Select(f=>new FileInfo(Chemin(bin,f))).ToArray();
                string marque=String.Join("|",fichiers.Select(f=>f.Length+"."+f.LastWriteTimeUtc.Ticks));
                lock(cacheVue){
                    string avant;
                    if(cacheVue.TryGetValue(cle,out avant)&&avant==marque)return true;
                    cacheVue.Remove(cle);
                    if(!OptionPrete(bin,option))return false;
                    cacheVue[cle]=marque;
                    return true;
                }
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }

        static bool Conforme(string fichier, FichierOfficiel f) {
            try {
                if (!File.Exists(fichier) || new FileInfo(fichier).Length != f.Taille) return false;
                for (string p = Path.GetFullPath(fichier); p != null; p = Path.GetDirectoryName(p))
                    Gpt.Plain(p);
                return String.Equals(Hachage.Fichier(fichier, null, CancellationToken.None),
                                     f.Sha256, StringComparison.OrdinalIgnoreCase);
            } catch (IOException) { return false; }
              catch (UnauthorizedAccessException) { return false; }
        }

        static void Verifier(string fichier, FichierOfficiel f) {
            if (!Conforme(fichier, f))
                throw new InvalidDataException(f.Nom + " ne correspond pas au fichier officiel.");
            if (f.Signataire != null) {
                string refus = Authenticode.Verifier(fichier, f.Signataire);
                if (refus != null) throw new InvalidDataException(f.Nom + " — " + refus);
            }
        }

        static IEnumerable<string> OriginesLocales() {
            if(!Chemins.DonneesDetournees){
                if(Profils115.Personnel)yield return Path.Combine(Profils115.RacineMods,"VODKA");
                yield return Path.Combine(Gpt.Root,"modules","r8-online","D090CA890752","VODKA");
            }
            // Ancien ZIP extrait à côté du nouveau launcher. On ne parcourt pas le
            // disque et on n'exécute rien dans les précédents dossiers du joueur.
            yield return Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "R8", "VODKA");
            string launcher = Path.GetDirectoryName(typeof(RuntimesXS).Assembly.Location);
            if (!String.IsNullOrWhiteSpace(launcher))
                yield return Path.Combine(launcher, "R8", "VODKA");
            yield return Path.Combine(OnlineXS.Local, "R8", "VODKA");
            yield return Path.Combine(Gpt.Pack(Gpt.ProfileRoot), "VODKA");
            yield return Path.Combine(Gpt.Pack(Gpt.Root), "VODKA");
            yield return Path.Combine(Gpt.Pack(Gpt.ProfileS), "VODKA");
            yield return Path.Combine(Gpt.Pack(OnlineXS.Ancien),"VODKA");
            yield return Path.Combine(Gpt.Pack(DuoSetup.Profile(OnlineXS.Ancien,"S")),"VODKA");
            yield return Path.Combine(CoopGpt.Root,"bin");
            yield return Gpt.EngineDir;
            yield return Path.GetDirectoryName(ModsGpt.Moteur);
            yield return Path.Combine(CommunR4.Workspace, "VODKA");
        }

        static void Recevoir(FichierOfficiel f, string sortie) {
            long maximum = f.Dans == null ? f.Taille : SourcesOfficielles.TailleArchiveMax;
            using (var entree = SourcesOfficielles.Ouvrir(SourcesOfficielles.Adresse(f.Url), 0, CancellationToken.None))
            using (var fichier = new FileStream(sortie, FileMode.CreateNew, FileAccess.Write, FileShare.None)) {
                var tampon = new byte[65536];
                int n;
                while ((n = entree.Read(tampon, 0, tampon.Length)) > 0) {
                    if (fichier.Position + n > maximum)
                        throw new InvalidDataException(f.Paquet + " dépasse la taille permise.");
                    fichier.Write(tampon, 0, n);
                }
                fichier.Flush(true);
            }
            if (f.Dans != null && !String.Equals(Hachage.Fichier(sortie, null, CancellationToken.None),
                    f.Sha256Archive, StringComparison.OrdinalIgnoreCase))
                throw new InvalidDataException("Archive officielle non conforme pour " + f.Paquet + ".");
        }

        static void Paquet(string bin, FichierOfficiel[] fichiers, bool toutesLesNotices, Action<string> dire) {
            // Une zone courte, sur le même volume que la destination. Ne remplacer
            // aucun fichier avant validation de tout le paquet de cet éditeur.
            string travail = Path.Combine(bin, ".xs-" + Guid.NewGuid().ToString("N"));
            string archive = Path.Combine(travail, "officiel.zip");
            var aPoser = new List<FichierOfficiel>();
            bool telecharge = false;
            try {
                foreach (var f in fichiers.OrderBy(x => x.Signataire == null ? 1 : 0)) {
                    string refus = SourcesOfficielles.Refus(f.Nom, f.Url, f.Dans, f.Sha256Archive, f.Signataire);
                    if (refus != null) throw new InvalidDataException(f.Nom + " — " + refus);
                    string cible = Chemin(bin, f);
                    Gpt.MakeFolder(Path.GetDirectoryName(cible));
                    if (File.Exists(cible)) Gpt.Plain(cible);
                    if (Conforme(cible, f)) {
                        if (f.Signataire != null) {
                            string erreur = Authenticode.Verifier(cible, f.Signataire);
                            if (erreur != null) throw new InvalidDataException(f.Nom + " — " + erreur);
                        }
                        continue;
                    }
                    string local = OriginesLocales().Distinct(StringComparer.OrdinalIgnoreCase)
                        .Select(d => Chemin(d, f)).FirstOrDefault(p => Conforme(p, f));
                    // Si toutes les DLL sont déjà sur ce PC, aucun accès extérieur
                    // pour une notice manquante. Chaque nouveau téléchargement
                    // récupère en revanche les notices officielles du paquet.
                    if (local == null && f.Signataire == null && !toutesLesNotices && !telecharge) continue;
                    Gpt.MakeFolder(travail);
                    string copie = Path.Combine(travail, f.Nom);
                    if (local != null) {
                        dire("Copie locale vérifiée · " + f.Nom);
                        File.Copy(local, copie);
                    } else if (f.Dans == null) {
                        dire("Téléchargement officiel · " + f.Nom);
                        Recevoir(f, copie);
                        telecharge = true;
                    } else {
                        if (!File.Exists(archive)) {
                            dire("Téléchargement officiel · " + f.Paquet);
                            Recevoir(f, archive);
                            telecharge = true;
                        }
                        SourcesOfficielles.Extraire(archive, f.Dans, copie, f.Taille, CancellationToken.None);
                    }
                    Verifier(copie, f);
                    aPoser.Add(f);
                }
                if(aPoser.Count>0&&GptUpdate.GameActive)throw new IOException("Installation différée pendant la partie.");
                foreach (var f in aPoser) {
                    string cible = Chemin(bin, f);
                    Gpt.MakeFolder(Path.GetDirectoryName(cible));
                    GptUpdate.Swap(Path.Combine(travail, f.Nom), cible);
                }
            } finally {
                if (Directory.Exists(travail)) {
                    Gpt.Plain(travail);
                    foreach (string nom in fichiers.Select(f => f.Nom).Concat(new[] { "officiel.zip" })) {
                        string p = Path.Combine(travail, nom);
                        if (File.Exists(p)) File.Delete(p);
                    }
                    Directory.Delete(travail, false);
                }
            }
        }

        internal static void Preparer(string bin, Action<string> progression, bool options) {
            if (String.IsNullOrWhiteSpace(bin) || !Path.IsPathRooted(bin))
                throw new ArgumentException("Dossier du moteur requis.", "bin");
            Action<string> dire = progression ?? delegate { };
            foreach (string dossier in options ? new[] { "D3D12", "dlss", "fsr" } : new[] { "D3D12" }) {
                var fichiers = SourcesOfficielles.Connus.Where(f => f.Dossier == dossier).ToArray();
                dire("Vérification · " + fichiers[0].Paquet);
                Paquet(bin, fichiers, options, dire);
            }
            dire(options ? "Direct3D 12, DLSS et FSR prêts" : "Direct3D 12 prêt");
        }

        // Le kit de reconstruction DLSS ne contient pas Streamline. Utiliser
        // le même module que le solo, vérifié hors du dossier de chaque série.
        internal static string PreparerGeneration(Action<string> progression) {
            int max=Gpt.MaxCard.Value;
            if(max<2)return "DLSS-G non proposé sur cette carte.";
            try {
                var suivi=new GptUpdate.Attempt {Stage="Vérification de NVIDIA DLSS-G…"};
                if(progression!=null)progression(suivi.Stage);
                KitStreamline.Install(suivi);
                if(!KitStreamline.CheckForLaunch())throw new InvalidDataException("Streamline incomplet.");
                return max==4?"DLSS-G vérifié. Jusqu’à ×4 selon le pilote.":"DLSS-G vérifié. Jusqu’à ×2 selon le pilote.";
            } catch(KitStreamline.InUse) {
                return "Préparation de DLSS-G différée. Réessaie hors partie.";
            } catch(Exception e) when (e is IOException || e is UnauthorizedAccessException || e is InvalidDataException
                || e is InvalidOperationException || e is System.Runtime.InteropServices.COMException
                || e is System.Security.SecurityException || e is System.Security.Cryptography.CryptographicException
                || e is DllNotFoundException || e is EntryPointNotFoundException || e is System.Net.WebException
                || e is OperationCanceledException || e is TimeoutException) {
                return "DLSS-G indisponible. Réessaie la préparation du module NVIDIA.";
            }
        }

        internal static void GenerationOnline(StringDictionary env) {
            int max=Gpt.MaxCard.Value;
            ConfigurerGeneration(env,max,max>=2&&KitStreamline.CheckForLaunch());
        }
        internal static void ConfigurerGeneration(StringDictionary env,int max,bool verifie) {
            // Une variable imposée verrouille sa ligne dans F10. Ne pas imposer
            // de fournisseur, de multiplicateur ni d'activation de Reflex.
            foreach(string k in new[]{"LARP_FRAME_GENERATOR","LARP_FRAME_GENERATION","LARP_REFLEX",
                "LARP_STREAMLINE_DIR","LARP_HNH_KIT_PARESSEUX","LARP_HNH_FG_MAX"})env.Remove(k);
            if(!verifie||(max!=2&&max!=4))return;
            // Le chargement différé exige de quitter la partie pour activer
            // DLSS-G. Charger le kit dès le démarrage, la génération reste au
            // choix du joueur et la capacité effective est demandée au pilote.
            env["LARP_STREAMLINE_DIR"]=Gpt.StreamlinePath;
            env["LARP_HNH_FG_MAX"]=max.ToString(System.Globalization.CultureInfo.InvariantCulture);
        }

        // Même préférence que le réglage de la première partie (C1927.InitPicture).
        static string Choisir(Dxgi.Carte carte) {
            if (carte == null) return null;
            if (carte.Fabricant == 0x10de && (carte.Nom ?? "").IndexOf("RTX", StringComparison.OrdinalIgnoreCase) >= 0)
                return "dlss";
            return "fsr";
        }

        // Les fichiers Streamline vérifiés ne garantissent pas la prise en
        // charge de DLSS-G par le pilote. Toujours préparer aussi FSR.
        // Ici : la partie en dépend-elle déjà (RTX 20/30, autre marque, kit ou DLSS absent), ou n'est-ce que le repli ?
        internal static bool BesoinFsr(bool toutes,bool demandeFsr,string option,int max,bool kit,bool dlss) {
            return toutes||demandeFsr||option=="fsr"||(option=="dlss"&&(!dlss||max<2||!kit));
        }
        static bool IncidentOption(Exception e) {
            return e is IOException||e is UnauthorizedAccessException||e is InvalidDataException
                ||e is InvalidOperationException||e is System.Runtime.InteropServices.COMException
                ||e is System.Security.SecurityException||e is System.Security.Cryptography.CryptographicException
                ||e is DllNotFoundException||e is EntryPointNotFoundException||e is System.Net.WebException
                ||e is OperationCanceledException||e is TimeoutException;
        }
        internal static string PreparerOnline(string bin,Action<string> progression,bool toutes) {
            Action<string> dire=progression??delegate{};
            Preparer(bin,dire,false);
            return "DirectX 12 prêt. "+PreparerOptions(bin,dire,toutes,true);
        }
        internal static string PreparerOptions(string bin,Action<string> dire,bool toutes,bool verifierKit) {
            var carte=Gpt.CarteGeneration.Value;
            string option=Choisir(carte);
            var etat=new List<string>();
            if(carte==null)etat.Add("Carte non détectée. Vérification du mode FSR.");
            Func<string,bool> preparer=type=>{
                var fichiers=SourcesOfficielles.Connus.Where(f=>f.Dossier==type).ToArray();
                try{
                    dire("Vérification · "+fichiers[0].Paquet);
                    Paquet(bin,fichiers,toutes,dire);
                }catch(Exception e)when(IncidentOption(e)){
                    Journal.Erreur("Préparation Online "+type,e);
                    dire("Préparation incomplète · "+type.ToUpperInvariant());
                }
                return OptionPrete(bin,type);
            };
            int max=Gpt.MaxCard.Value;
            bool dlss=false;
            if(toutes||option=="dlss"||max>=2){
                dlss=preparer("dlss");
                etat.Add(dlss?"DLSS prêt.":"DLSS indisponible.");
            }
            if(verifierKit&&max>=2)etat.Add(PreparerGeneration(dire));
            bool requis=BesoinFsr(toutes,Hnh.GenerationOnline.ProfilFsr(),option,max,max>=2&&KitStreamline.CheckForLaunch(),dlss);
            etat.Add(preparer("fsr")?"FSR prêt.":requis?"FSR indisponible.":"FSR de secours indisponible.");
            return String.Join(" ",etat);
        }
    }
}
