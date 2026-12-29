// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;

namespace Hnh {
    // Le launcher en français ou en anglais. Les pages neuves donnent leurs deux textes côte à côte : L("…","…"). Les autres ne
    // connaissent que le français : à l’assemblage, langue\appliquer.py entoure leurs textes de Langue.F("…"), qui les cherche dans le
    // dictionnaire (LangueEn.cs, fabriqué depuis langue\en.tsv). Un texte rangé dans une table se traduit au moment où il se pose dans
    // la fenêtre. Le journal du launcher peut mêler les deux langues.
    static class Langue {
        // Messages supplémentaires de l’installation publique.
        static Langue(){
            LangueEn.Mots["HNH FG ×3 et ×4   /   RTX 40"]="HNH FG ×3 and ×4   /   RTX 40";
            LangueEn.Mots["NVIDIA DLSS-G   /   Solo et Duo"]="NVIDIA DLSS-G   /   Solo and Duo";
            LangueEn.Mots["Canal"]="Channel";
            LangueEn.Mots["Moteur, Duo, Histoire de l’hôte, LarpCity 1.2.4, 4PlayersCoop 1.1.0 et Node.js."]="Engine, Duo, Host Story, LarpCity 1.2.4, 4PlayersCoop 1.1.0 and Node.js.";
            LangueEn.Mots["Composants installés. Clique sur « Mettre à jour » pour vérifier les fichiers."]="Components installed. Click “Update” to verify the files.";
            LangueEn.Mots["Installation différée. Termine l’opération en cours et clique sur « Mettre à jour »."]="Installation postponed. Finish the current task and click “Update”.";
            LangueEn.Mots["Installation des composants du launcher…"]="Installing launcher components…";
            LangueEn.Mots["PC43 R4, PC43 R3, Histoire de l’hôte, LarpCity 1.2.4, 4PlayersCoop 1.1.0 et Node.js sont prêts."]="PC43 R4, PC43 R3, Host Story, LarpCity 1.2.4, 4PlayersCoop 1.1.0 and Node.js are ready.";
            LangueEn.Mots["Installation interrompue."]="Installation interrupted.";
            LangueEn.Mots[" Clique sur « Mettre à jour » pour réessayer."]=" Click “Update” to try again.";
            LangueEn.Mots["Préparer 1.9.43 R4 pour "]="Set up 1.9.43 R4 for ";
            LangueEn.Mots["Ta progression sera copiée depuis le premier profil disponible dans cet ordre – R3, PC43, 1.9.42 ou ton profil habituel. R4 utilise ses propres sauvegardes, réglages et cache. Le premier lancement peut être plus lent."]="Progress will be copied from the first available profile in this order – R3, PC43, 1.9.42 or your usual profile. R4 has separate saves, settings and cache. The first launch may take longer.";
            LangueEn.Mots["Solo Series X en DirectX 12. Copie ta progression dans un profil séparé."]="Series X solo in DirectX 12. Copy your progress into a separate profile.";
            LangueEn.Mots["1.9.43 R4  ·  Solo Series X en DirectX 12. Sauvegarde et cache séparés."]="1.9.43 R4  ·  Series X solo in DirectX 12. Separate saves and cache.";
        }
        internal static bool Anglais;
        // Pour les essais : les textes encore en français montrés pendant que le launcher est en anglais.
        internal static HashSet<string> Restes;
        static readonly CultureInfo CultureFr=CultureInfo.GetCultureInfo("fr-FR"), CultureEn=CultureInfo.GetCultureInfo("en-GB");
        internal static CultureInfo Culture {get{return Anglais?CultureEn:CultureFr;}}
        static string Fichier {get{return Path.Combine(Gpt.Root,"langue.txt");}}

        internal static void Lire(){Anglais=EnAnglais(Fichier,CultureInfo.CurrentUICulture);}
        // Le choix enregistré ; sans lui, la langue de Windows : français, ou sinon anglais.
        internal static bool EnAnglais(string fichier,CultureInfo windows){
            try{
                if(File.Exists(fichier)&&new FileInfo(fichier).Length<=16){
                    string choix=File.ReadAllText(fichier).Trim();
                    if(choix=="fr"||choix=="en")return choix=="en";
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return windows.TwoLetterISOLanguageName!="fr";
        }
        internal static void Choisir(bool en){
            Gpt.Atomic(Fichier,Encoding.ASCII.GetBytes(en?"en":"fr"));
            Passer(en);
        }
        // Une phrase écrite en anglais peut rester en mémoire (un état, un résultat) : après un retour au français, le dictionnaire à
        // l’envers la remet en français. Les mots courts, qui peuvent être les mêmes dans les deux langues, n’en font pas partie.
        static Dictionary<string,string> retour;
        internal static void Passer(bool en){
            if(Anglais&&!en&&retour==null){
                retour=new Dictionary<string,string>(StringComparer.Ordinal);
                foreach(var m in LangueEn.Mots)if(m.Value.Length>=12&&m.Value.IndexOf(' ')>0&&!retour.ContainsKey(m.Value))retour.Add(m.Value,m.Key);
            }
            Anglais=en;
        }

        internal static string L(string fr,string en){return Anglais?en:fr;}
        internal static string Pourcent(int n){return n+(Anglais?"%":"\u00a0%");}
        // Un texte du dictionnaire, tel quel, sinon sans ses espaces de bord.
        internal static string F(string fr){return Anglais?Chercher(LangueEn.Mots,fr):fr;}
        static string Chercher(Dictionary<string,string> mots,string s){
            string trouve;
            if(String.IsNullOrEmpty(s))return s;
            if(mots.TryGetValue(s,out trouve))return trouve;
            string nu=s.Trim();
            if(nu.Length>0&&nu.Length<s.Length&&mots.TryGetValue(nu,out trouve)){
                int debut=s.IndexOf(nu,StringComparison.Ordinal);
                return s.Substring(0,debut)+trouve+s.Substring(debut+nu.Length);
            }
            // Une phrase avec des nombres : son modèle est rangé avec « # » à leur place, dans le même ordre dans les deux langues.
            var n=Nombres.Matches(s);
            if(n.Count>0&&mots.TryGetValue(Nombres.Replace(s,"#"),out trouve)){
                int i=0;
                return Diese.Replace(trouve,x=>i<n.Count?n[i++].Value:"#");
            }
            return s;
        }
        static readonly Regex Nombres=new Regex("[0-9]+",RegexOptions.CultureInvariant), Diese=new Regex("#",RegexOptions.CultureInvariant);
        static string Morceaux(Dictionary<string,string> mots,string s){
            string t=Chercher(mots,s);
            if(!ReferenceEquals(t,s))return t;
            // Une phrase ou une colonne à la fois.
            var m=Coupes.Split(s);
            bool change=false;
            for(int i=0;i<m.Length;i+=2){
                string f=Chercher(mots,m[i]);
                if(!ReferenceEquals(f,m[i])){m[i]=f;change=true;}
            }
            return change?String.Concat(m):s;
        }
        // Un texte qui se pose dans la fenêtre.
        internal static string Voir(string s){
            if(String.IsNullOrEmpty(s))return s;
            if(!Anglais)return Colle(retour==null?s:Morceaux(retour,s));
            string t=Typographie(Morceaux(LangueEn.Mots,s));
            if(Restes!=null&&Francais(t))Restes.Add(t);
            return t;
        }
        // En français, un guillemet, « : », « ? » ou « % » ne commence jamais une ligne : son espace ne se coupe pas.
        static string Colle(string s){
            char[] c=null;
            for(int i=s.IndexOf(' ');i>=0;i=s.IndexOf(' ',i+1)){
                bool avant=i+1<s.Length&&"»:;?!%".IndexOf(s[i+1])>=0&&(i+2==s.Length||" \n.,)»…".IndexOf(s[i+2])>=0);
                if(!avant&&(i==0||s[i-1]!='«'))continue;
                if(c==null)c=s.ToCharArray();
                c[i]='\u00a0';
            }
            return c==null?s:new String(c);
        }
        static readonly Regex Coupes=new Regex(@"(\n|\s{2,}[·/•—–|]\s{2,}| [·/•—–] |(?<=[.!?…:]) )",RegexOptions.CultureInvariant);
        static readonly Regex Ouvrant=new Regex(@"«[ \u00a0\u202f]?"), Fermant=new Regex(@"[ \u00a0\u202f]?»"), Avant=new Regex(@"(?<=\S)[ \u00a0\u202f](?=[:;?!%](\s|$))");
        // Les guillemets et la ponctuation à l’anglaise.
        static string Typographie(string s){
            if(s.IndexOf('«')>=0||s.IndexOf('»')>=0)s=Fermant.Replace(Ouvrant.Replace(s,"“"),"”");
            return Avant.Replace(s,"");
        }
        static readonly Regex Mots=new Regex(@"[éèêëàâùûçôîïœ«»]|\b(le|la|les|un|une|des|du|et|est|sont|pas|sur|dans|pour|avec|sans|aucune?|ta|ton|tes|ce|cette|ces|qui|que|par|au|aux|jeu|partie|parties|carte|fermer|ouvrir|jouer|choisir|annuler|relance|lance|coupe|copie|dossier|fichier|fichiers|moteur|mode histoire|en cours|secondes|heures)\b",
            RegexOptions.IgnoreCase|RegexOptions.CultureInvariant);
        internal static bool Francais(string s){return Mots.IsMatch(s);}

        static bool pose;
        // Boutons, cases, lignes de listes, bulles d’aide et noms lus par le Narrateur : traduits quand ils se posent. Les textes simples
        // le sont par TexteHnh.
        internal static void Installer(){
            if(pose)return;
            pose=true;
            CoerceValueCallback voir=(d,v)=>v is string?Voir((string)v):v;
            ContentControl.ContentProperty.OverrideMetadata(typeof(ButtonBase),new FrameworkPropertyMetadata(null,null,voir));
            ContentControl.ContentProperty.OverrideMetadata(typeof(ListBoxItem),new FrameworkPropertyMetadata(null,null,voir));
            FrameworkElement.ToolTipProperty.OverrideMetadata(typeof(FrameworkElement),new FrameworkPropertyMetadata(null,null,voir));
            AutomationProperties.NameProperty.OverrideMetadata(typeof(FrameworkElement),new UIPropertyMetadata(String.Empty,null,voir));
        }
        // Les lignes d’une liste déroulante. Toutes ces listes se lisent par leur rang, jamais par leur texte.
        internal static string[] Liste(IEnumerable<string> lignes){return lignes.Select(Voir).ToArray();}
    }
    // Un texte de la fenêtre, traduit quand il se pose.
    sealed class TexteHnh : TextBlock {
        static TexteHnh(){
            TextProperty.OverrideMetadata(typeof(TexteHnh),new FrameworkPropertyMetadata(String.Empty,
                FrameworkPropertyMetadataOptions.AffectsMeasure|FrameworkPropertyMetadataOptions.AffectsRender,null,(d,v)=>Langue.Voir((string)v??"")));
        }
    }
}
