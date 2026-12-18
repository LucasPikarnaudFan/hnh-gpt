// HNH Launcher : ses propres réglages, et les quatre clés qu'il écrit dans ceux du lanceur.
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;

namespace Hnh
{
    // %LOCALAPPDATA%\HNH-Launcher\reglages.json
    sealed class ReglagesAppli
    {
        public string Installation = "";
        public string Source = "";
        public string DerniereSourcePreparee = "";
        public string DernierControleSource = "";
        // Le préréglage retenu pour chaque installation (clé : son dossier en minuscules), et
        // s'il vient d'un choix de la personne ou de la détection.
        public JsonObjet Prereglages = new JsonObjet();
        // Une mise à jour du launcher qui a échoué n'est pas retentée toute seule.
        public string MajEchoueeVersion = "";
        public string MajEchoueeSha = "";
        public string MajEchoueeRaison = "";
        // « victory.exe hardware » n'existe pas dans cet exemplaire de l'outil (taille|date).
        public string MaterielAbsentPour = "";
        // Le cache de shaders a été vidé par le launcher à cette date : préparation à refaire.
        public string CacheVideLe = "";
        // Le partage des mises à jour avec les autres PC de la maison (Partage.cs). Les deux codes
        // sont gardés chiffrés pour ce compte Windows (DPAPI) : ce fichier copié ailleurs ne les
        // donne pas. Le sel change avec le code.
        public bool PartageAuto;
        public string PartageCode = "";
        public string PartageSel = "";
        // Le partage passe aussi par ce réseau privé virtuel (Reseaux.Possibles : « Radmin VPN »),
        // pour les PC hors de la maison. Vide : la maison seulement. Rien n'y passe sans le code.
        public string PartageVpn = "";
        // Côté PC qui prend ses mises à jour sur un autre : le code de ce PC, et sa dernière adresse.
        public string CodeReseau = "";
        public string SourceReseauIp = "";
        // La base du jeu (Vodka.cs) : la clé d'un paquet VODKA (hnh-vodka, vodka...), « secours »
        // (l'ancienne base, outil\victory.exe), ou « » : le premier paquet VODKA prêt.
        public string BaseJeu = "";
        // (1.7.1) La config de ce PC (ConfigPc) : « Revenir aux réglages d'origine » coupe ses préréglages (config_auto
        // false) ; l'image de la config déjà posée (« niveau:clé », une fois par config) ; les lignes d'image de settings.ini
        // d'avant (« resolution|upscaler|upscaler_mode », « » : pas de settings.ini), pour le retour.
        public bool ConfigAuto = true;
        public string ConfigImagePosee = "";
        public string ImageAvantConfig = "";

        public static string Fichier { get { return Path.Combine(Chemins.DonneesAppli, "reglages.json"); } }

        public static ReglagesAppli Charger()
        {
            var r = new ReglagesAppli();
            try
            {
                if (!File.Exists(Fichier)) return r;
                object o = Json.Lire(File.ReadAllText(Fichier, Encoding.UTF8));
                r.Installation = Json.Txt(o, "installation", "");
                r.Source = Json.Txt(o, "source", "");
                r.DerniereSourcePreparee = Json.Txt(o, "derniere_source_preparee", "");
                r.DernierControleSource = Json.Txt(o, "dernier_controle_source", "");
                r.Prereglages = Json.Obj(o, "prereglages") ?? new JsonObjet();
                JsonObjet m = Json.Obj(o, "maj_echouee");
                r.MajEchoueeVersion = Json.Txt(m, "version", "");
                r.MajEchoueeSha = Json.Txt(m, "sha256", "");
                r.MajEchoueeRaison = Json.Txt(m, "raison", "");
                r.MaterielAbsentPour = Json.Txt(o, "materiel_absent_pour", "");
                r.CacheVideLe = Json.Txt(o, "cache_vide_le", "");
                r.PartageAuto = Json.Bool(o, "partage_auto") ?? false;
                r.PartageCode = Json.Txt(o, "partage_code", "") ?? "";
                r.PartageSel = Json.Txt(o, "partage_sel", "") ?? "";
                if (!Protocole.Hex(r.PartageSel, 32)) r.PartageSel = "";
                r.PartageVpn = Json.Txt(o, "partage_vpn", "") ?? "";
                if (Array.IndexOf(Reseaux.Possibles, r.PartageVpn) < 0) r.PartageVpn = "";
                r.CodeReseau = Json.Txt(o, "code_reseau", "") ?? "";
                r.SourceReseauIp = Json.Txt(o, "source_reseau_ip", "") ?? "";
                r.BaseJeu = Json.Txt(o, "base_jeu", "") ?? "";
                r.ConfigAuto = Json.Bool(o, "config_auto") ?? true;
                r.ConfigImagePosee = Json.Txt(o, "config_image_posee", "") ?? "";
                r.ImageAvantConfig = Json.Txt(o, "image_avant_config", "") ?? "";
            }
            catch (Exception e)
            {
                Journal.Erreur("Réglages de l'application illisibles (" + Fichier + ") : valeurs par défaut", e);
            }
            return r;
        }

        public void Enregistrer()
        {
            try
            {
                var o = new JsonObjet();
                o["format"] = 1L;
                o["installation"] = Installation ?? "";
                o["source"] = Source ?? "";
                o["derniere_source_preparee"] = DerniereSourcePreparee ?? "";
                o["dernier_controle_source"] = DernierControleSource ?? "";
                o["prereglages"] = Prereglages;
                o["maj_echouee"] = new JsonObjet().Avec("version", MajEchoueeVersion ?? "").Avec("sha256", MajEchoueeSha ?? "").Avec("raison", MajEchoueeRaison ?? "");
                o["materiel_absent_pour"] = MaterielAbsentPour ?? "";
                o["cache_vide_le"] = CacheVideLe ?? "";
                o["partage_auto"] = PartageAuto;
                o["partage_code"] = PartageCode ?? "";
                o["partage_sel"] = PartageSel ?? "";
                o["partage_vpn"] = PartageVpn ?? "";
                o["code_reseau"] = CodeReseau ?? "";
                o["source_reseau_ip"] = SourceReseauIp ?? "";
                o["base_jeu"] = BaseJeu ?? "";
                o["config_auto"] = ConfigAuto;
                o["config_image_posee"] = ConfigImagePosee ?? "";
                o["image_avant_config"] = ImageAvantConfig ?? "";
                Directory.CreateDirectory(Chemins.DonneesAppli);
                string tmp = Fichier + ".tmp";
                File.WriteAllText(tmp, Json.Ecrire(o), new UTF8Encoding(false));
                Natif.Remplacer(tmp, Fichier);
            }
            catch (Exception e)
            {
                Journal.Erreur("Réglages de l'application non enregistrés", e);
            }
        }

        static string Cle(string installation) { return Chemins.Propre(installation).ToLowerInvariant(); }

        public string PrereglageNote(string installation, out bool choisi)
        {
            JsonObjet p = Json.Obj(Prereglages, Cle(installation));
            choisi = Json.Bool(p, "choisi") ?? false;
            return Json.Txt(p, "valeur", "");
        }

        public void NoterPrereglage(string installation, string valeur, bool choisi)
        {
            Prereglages[Cle(installation)] = new JsonObjet().Avec("valeur", valeur).Avec("choisi", choisi);
        }
    }

    // outil\lanceur-reglages.json : le fichier des choix du lanceur PowerShell. L'application y
    // écrit quatre clés (Prereglage, PleinEcran, CompteurFps, DiagCarte) et garde tout le reste
    // tel quel, à l'octet près. Le fichier est écrit par PowerShell 5.1 (ConvertTo-Json puis
    // Set-Content -Encoding ascii, dans Save-Reglages) : quatre espaces de retrait, deux
    // espaces après les deux-points, fins de ligne CR LF, ASCII sans marque d'ordre.
    static class ReglagesLanceur
    {
        public static readonly string[] Prereglages = { "series-x", "intermediaire", "series-s", "tres-bas" };

        public static string Chemin(string racine) { return Path.Combine(racine, "outil", "lanceur-reglages.json"); }

        // Le contenu du fichier, ou null s'il n'existe pas ou ne se lit pas.
        public static JsonObjet Lire(string racine)
        {
            try
            {
                string f = Chemin(racine);
                if (!File.Exists(f)) return null;
                int marque;
                Encoding codage = Codage(File.ReadAllBytes(f), out marque);
                byte[] o = File.ReadAllBytes(f);
                return Json.Lire(codage.GetString(o, marque, o.Length - marque)) as JsonObjet;
            }
            catch { return null; }
        }

        static Encoding Codage(byte[] o, out int marque)
        {
            marque = 0;
            if (o.Length >= 3 && o[0] == 0xEF && o[1] == 0xBB && o[2] == 0xBF) { marque = 3; return new UTF8Encoding(true); }
            if (o.Length >= 2 && o[0] == 0xFF && o[1] == 0xFE) { marque = 2; return new UnicodeEncoding(false, true); }
            if (o.Length >= 2 && o[0] == 0xFE && o[1] == 0xFF) { marque = 2; return new UnicodeEncoding(true, true); }
            // Sans marque d'ordre : un octet, un caractère, pour rendre chaque octet tel qu'il est.
            return Encoding.GetEncoding(28591);
        }

        static string Valeur(object v)
        {
            if (v is bool) return (bool)v ? "true" : "false";
            if (v is int || v is long) return Convert.ToString(v, System.Globalization.CultureInfo.InvariantCulture);
            return Json.Chaine(Convert.ToString(v, System.Globalization.CultureInfo.InvariantCulture), true);
        }

        // Le nouveau texte du fichier, avec ces clés écrites ou ajoutées. « ancien » peut être null.
        public static string Modifier(string ancien, IList<KeyValuePair<string, object>> valeurs)
        {
            List<JsonMembre> membres = null;
            JsonObjet o = null;
            if (!string.IsNullOrWhiteSpace(ancien))
            {
                try { o = Json.LireAvecPlaces(ancien, out membres); } catch { o = null; }
            }
            if (o == null)
            {
                // Pas de fichier lisible : un fichier neuf, à la façon de PowerShell 5.1, avec ces seules clés.
                var sb = new StringBuilder("{\r\n");
                for (int i = 0; i < valeurs.Count; i++)
                    sb.Append("    ").Append(Json.Chaine(valeurs[i].Key, true)).Append(":  ").Append(Valeur(valeurs[i].Value)).Append(i + 1 < valeurs.Count ? ",\r\n" : "\r\n");
                sb.Append("}\r\n");
                return sb.ToString();
            }
            string nl = ancien.Contains("\r\n") ? "\r\n" : "\n";
            string retrait = "    ";
            string apres = "  ";
            if (membres.Count > 0)
            {
                JsonMembre m = membres[0];
                int debutLigne = ancien.LastIndexOf('\n', Math.Max(0, m.DebutCle - 1));
                string avant = ancien.Substring(debutLigne + 1, m.DebutCle - debutLigne - 1);
                if (avant.Trim().Length == 0) retrait = avant;
                int deuxPoints = ancien.LastIndexOf(':', m.DebutValeur - 1, m.DebutValeur - m.DebutCle);
                if (deuxPoints >= 0) apres = ancien.Substring(deuxPoints + 1, m.DebutValeur - deuxPoints - 1);
            }
            // Les retouches, appliquées de la fin vers le début pour que les places restent justes.
            var retouches = new List<Tuple<int, int, string>>();
            var ajouts = new StringBuilder();
            foreach (var kv in valeurs)
            {
                JsonMembre trouve = null;
                foreach (JsonMembre m in membres) if (m.Cle == kv.Key) trouve = m;
                if (trouve != null) retouches.Add(Tuple.Create(trouve.DebutValeur, trouve.FinValeur - trouve.DebutValeur, Valeur(kv.Value)));
                else
                {
                    if (membres.Count > 0 || ajouts.Length > 0) ajouts.Append(',');
                    ajouts.Append(nl).Append(retrait).Append(Json.Chaine(kv.Key, true)).Append(':').Append(apres).Append(Valeur(kv.Value));
                }
            }
            if (ajouts.Length > 0)
            {
                int ou;
                if (membres.Count > 0) ou = membres[membres.Count - 1].FinValeur;
                else { ou = ancien.IndexOf('{') + 1; ajouts.Append(nl); }
                retouches.Add(Tuple.Create(ou, 0, ajouts.ToString()));
            }
            retouches.Sort((a, b) => b.Item1 != a.Item1 ? b.Item1.CompareTo(a.Item1) : a.Item2.CompareTo(b.Item2));
            var texte = new StringBuilder(ancien);
            foreach (var r in retouches)
            {
                texte.Remove(r.Item1, r.Item2);
                texte.Insert(r.Item1, r.Item3);
            }
            return texte.ToString();
        }

        // Écrit ces clés (et elles seules) dans outil\lanceur-reglages.json.
        public static void Ecrire(string racine, IList<KeyValuePair<string, object>> valeurs)
        {
            string f = Chemin(racine);
            string ancien = null;
            Encoding codage = Encoding.GetEncoding(28591);
            int marque = 0;
            if (File.Exists(f))
            {
                byte[] o = File.ReadAllBytes(f);
                codage = Codage(o, out marque);
                ancien = codage.GetString(o, marque, o.Length - marque);
                object essai;
                if (!string.IsNullOrWhiteSpace(ancien) && !Json.Essayer(ancien, out essai))
                {
                    // Illisible : gardé à côté, jamais supprimé.
                    string garde = f + ".sauvegarde-" + DateTime.Now.ToString("yyyyMMdd-HHmmss");
                    File.Copy(f, garde, false);
                    Journal.Alerte("lanceur-reglages.json illisible : copie gardée dans " + garde + ", fichier refait avec les seuls choix de l'application");
                    ancien = null;
                }
            }
            string nouveau = Modifier(ancien, valeurs);
            // (Relu avant d'être écrit : jamais un fichier que PowerShell ne saurait pas lire.)
            JsonObjet relu = Json.Lire(nouveau) as JsonObjet;
            if (relu == null) throw new InvalidOperationException("le nouveau contenu de lanceur-reglages.json n'est pas un objet JSON");
            foreach (var kv in valeurs) if (!relu.Contient(kv.Key)) throw new InvalidOperationException("clé « " + kv.Key + " » absente après écriture");
            Directory.CreateDirectory(Path.GetDirectoryName(f));
            string tmp = f + ".tmp-hnh";
            using (var flux = new FileStream(tmp, FileMode.Create, FileAccess.Write, FileShare.None))
            {
                if (marque > 0) { byte[] bom = codage.GetPreamble(); flux.Write(bom, 0, bom.Length); }
                byte[] octets = codage.GetBytes(nouveau);
                flux.Write(octets, 0, octets.Length);
                flux.Flush(true);
            }
            Natif.Remplacer(tmp, f);
            var dit = new StringBuilder();
            foreach (var kv in valeurs) dit.Append(dit.Length > 0 ? ", " : "").Append(kv.Key).Append(" = ").Append(Valeur(kv.Value));
            Journal.Info("lanceur-reglages.json : " + dit + " (" + f + ")");
        }

        // $true quand le lanceur.ps1 installé connaît le mot « Prereglage » tout seul. (Le mot
        // « BancPrereglages », qui s'y trouve déjà, ne compte pas.)
        public static bool LanceurConnaitPrereglage(string racine)
        {
            try
            {
                string f = Path.Combine(racine, "outil", "lanceur.ps1");
                if (!File.Exists(f)) return false;
                string t = File.ReadAllText(f);
                return System.Text.RegularExpressions.Regex.IsMatch(t, "(?<![A-Za-z0-9_])Prereglage(?![A-Za-z0-9_])");
            }
            catch { return false; }
        }
    }
}
