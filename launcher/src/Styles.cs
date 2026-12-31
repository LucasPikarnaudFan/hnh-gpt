// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Windows;

namespace Hnh {
    // La carte « Ambiance » : les couleurs et la météo, deux réglages du moteur HNH. Les versions du jeu qui ne les connaissent pas les
    // laissent de côté ; la carte reste alors grise.
    static class Rendu {
        // Les moteurs qui les connaissent : l’empreinte de leur vodka.exe. launcher_1120.py les ajoute d’après moteur-1120.txt.
        static readonly string[] Moteurs={};
        internal static readonly string[] Couleurs={"original","natural","vivid","cinema"}, Meteo={"original","often","very often"};
        internal static bool Connu {get{return Moteurs.Contains(CommunR4.Sha,StringComparer.OrdinalIgnoreCase);}}
        // La partie avec mods a son propre moteur, plus récent ou plus ancien que celui de la partie normale. Il dit lui-même ce qu’il
        // connaît : le nom de chaque réglage est écrit dans vodka.exe. Relu seulement quand ce fichier change.
        static string luMods;
        static bool connuMods;
        internal static bool ConnuMods {get{
            if(!ModsGpt.Present)return false;
            try{
                var f=new FileInfo(ModsGpt.Moteur);
                string marque=f.FullName+"|"+f.Length+"|"+f.LastWriteTimeUtc.Ticks;
                if(marque!=luMods){connuMods=Dedans(f.FullName,"hnh_colors")&&Dedans(f.FullName,"hnh_weather");luMods=marque;}
                return connuMods;
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }}
        // Ces lettres sont-elles quelque part dans ce fichier ?
        internal static bool Dedans(string fichier,string mot){
            byte[] m=Encoding.ASCII.GetBytes(mot), bloc=new byte[(1<<20)+m.Length];
            using(var f=new FileStream(fichier,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete,1<<16,FileOptions.SequentialScan)){
                int garde=0,n;
                while((n=f.Read(bloc,garde,1<<20))>0){
                    int fin=garde+n;
                    for(int i=Array.IndexOf(bloc,m[0],0,fin);i>=0&&i+m.Length<=fin;i=Array.IndexOf(bloc,m[0],i+1,fin-i-1)){
                        int k=1;
                        while(k<m.Length&&bloc[i+k]==m[k])k++;
                        if(k==m.Length)return true;
                    }
                    // La fin de ce bloc, au cas où le mot serait à cheval sur le suivant.
                    garde=Math.Min(m.Length-1,fin);
                    Buffer.BlockCopy(bloc,fin-garde,bloc,0,garde);
                }
            }
            return false;
        }
        // Un moteur plus récent compte les changements de temps en pour cent, et la pluie a son propre réglage : « hnh_rain » est écrit dans son
        // vodka.exe. Les autres ne comprennent que les trois mots de Meteo.
        internal static readonly string[] Rythme={"100%","150%","200%","300%","450%","600%","1000%"}, Pluie={"50%","100%","200%","300%","500%"};
        static readonly Dictionary<string,KeyValuePair<string,bool>> lusPluie=new Dictionary<string,KeyValuePair<string,bool>>(StringComparer.OrdinalIgnoreCase);
        static bool ConnaitPluie(string moteur){
            try{
                var f=new FileInfo(moteur);
                if(!f.Exists)return false;
                string marque=f.Length+"|"+f.LastWriteTimeUtc.Ticks;
                KeyValuePair<string,bool> deja;
                if(lusPluie.TryGetValue(moteur,out deja)&&deja.Key==marque)return deja.Value;
                bool oui=Dedans(moteur,"hnh_rain");
                lusPluie[moteur]=new KeyValuePair<string,bool>(marque,oui);
                return oui;
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        // Le moteur de la prochaine partie, avec ou sans les mods.
        internal static bool EnPourCent(bool mods){return mods?ConnuMods&&ConnaitPluie(ModsGpt.Moteur):Connu&&ConnaitPluie(Path.Combine(CommunR4.Workspace,"VODKA","vodka.exe"));}
        // Les anciens mots valent 100, 300 et 600 %. F10 et F4 posent aussi des valeurs qui n’ont pas de bouton ici.
        internal static string PourCent(IniVodka ini,string cle){
            string v=ini.Valeur(cle)??"";
            return v=="often"?"300%":v=="very often"?"600%":System.Text.RegularExpressions.Regex.IsMatch(v,@"\A[1-9][0-9]{1,3}%\z")?v:"100%";
        }
        // Sans ligne, ou avec un mot inconnu : comme le jeu d’origine.
        internal static string Valeur(IniVodka ini,string cle,string[] valeurs){
            string v=ini.Valeur(cle);
            return valeurs.Contains(v)?v:valeurs[0];
        }
    }
    // Les styles d’image de PC43 R4 : un clic pose les valeurs d’un style dans les réglages, « Mes réglages » remet celles d’avant. La
    // copie « settings.ini.mes-reglages » fait foi : tant qu’elle est là, un style est posé ; « settings.ini.style » dit lequel. Ce qui
    // change ailleurs entre-temps (F10, les autres boutons) reste. La génération d’images n’en fait pas partie.
    static class Styles {
        // Le plus beau style pose aussi les couleurs naturelles et la finesse des textures au loin ; un moteur qui ne les connaît pas les
        // laisse de côté. Ray Reconstruction et la distance d’affichage n’en font pas partie : c’est le choix du joueur.
        internal const string Mien="mien", Beaux="beaux", Net="net", Rapide="fps";
        // Le nom du plus beau style d’avant, quand le joueur a choisi de le garder. Les retours en un clic le connaissent aussi.
        const string BeauxAvant="beaux-avant";
        sealed class Ligne {internal string Cle,Valeur,Section;}
        static readonly string[] Image={"upscaler_mode=ultra quality","texture_detail=full","hnh_colors=natural","hnh_anisotropy=16x"};
        // Au plus haut, sauf ce qui coûtait trop à la carte pour ce qu’on en voit (mesuré le 28 déc. 2026) : la lumière indirecte garde le
        // nombre de sondes de la console, les structures de rayons sa valeur, les ombres des lampes sont un cran plus bas. « default » : la
        // valeur du jeu.
        static readonly string[] Avances={
            "bvh_quality=high","rt_directional_shadows=high","rt_local_shadows=medium","rt_lod_light_shadows=on",
            "rt_dynamic_shadows=on","shadow_alpha_shadow_quality=high","global_illumination_quality=high",
            "reflection_quality=ultra","lighting_quality=high","volumetrics_quality=default","volumetrics_lighting_quality=high",
            "mirror_quality=ultra","subsurface_scatter_quality=high","particle_quality=high","water_reflection_res_x=1024",
            "water_reflection_res_y=512","lens_flares_screen_res_div_exponent=1","pom_quality=high","shadow_grass_shadows=high",
            "grass_lod=1.5","tree_quality=high","imposter_quality=high","fur_display_quality=high","vehicle_hd_count=4",
            "weapon_max_texture_quality=ultra"};
        // Ce que posait ce style jusqu’à la 1.11.13 à la place de quatre d’entre elles.
        static readonly string[] Avant={"upscaler_mode=native","bvh_quality=ultra","rt_local_shadows=high","global_illumination_quality=ultra"};
        static Ligne Une(string v,string section){int i=v.IndexOf('=');return new Ligne{Cle=v.Substring(0,i),Valeur=v.Substring(i+1),Section=section};}
        // Ce que pose un style. Ses clés ne dépendent pas du profil.
        static List<Ligne> Couche(string nom,bool dlss,string sortie){
            if(nom==Beaux)return Image.Select(v=>Une(v,"picture")).Concat(Avances.Select(v=>Une(v,"untested"))).ToList();
            var valeurs=nom==Net?Clarte43.Image(false,dlss):nom==Rapide?Clarte43.Profile(dlss,Clarte43.Current(C1927.Platform,sortie),true):null;
            if(valeurs==null)throw new ArgumentOutOfRangeException("nom");
            Visuel42.Encode(valeurs);
            return valeurs.Select(kv=>new Ligne{Cle=kv.Key,Valeur=kv.Value,Section=Visuel42.Items.First(x=>x.Key==kv.Key).Experimental?"untested":"picture"}).ToList();
        }
        static string Garde(PaquetVodka p){return p.Reglages+".mes-reglages";}
        static string Nom(PaquetVodka p){return p.Reglages+".style";}
        // Une copie sans nom vient d’une version d’avant, qui ne connaissait que « Les plus beaux ».
        internal static string Actuel(PaquetVodka p){
            if(!File.Exists(Garde(p)))return Mien;
            try{
                string f=Nom(p);
                if(File.Exists(f)&&new FileInfo(f).Length<=16){
                    string n=File.ReadAllText(f).Trim();
                    if(n==Net||n==Rapide)return n;
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return Beaux;
        }
        // Toutes les valeurs de ce style sont-elles là ? Non si le jeu en a changé une (F10), ou si le style a changé depuis.
        internal static bool EnPlace(IniVodka ini,string nom){
            return nom==Mien||Couche(nom,ini.Valeur("upscaler")=="dlss",ini.Valeur("resolution")).All(l=>ini.Valeur(l.Cle)==l.Valeur);
        }
        // Un « plus beau » laissé par une version d’avant (il n’a pas de nom), avec au moins une de ses valeurs trop lourdes.
        internal static bool Ancien(PaquetVodka p,IniVodka ini){
            return Actuel(p)==Beaux&&!File.Exists(Nom(p))&&Avant.Any(v=>{var l=Une(v,"");return ini.Valeur(l.Cle)==l.Valeur;});
        }
        // Le joueur le garde comme il est : le style reçoit son nom, la question ne revient plus.
        internal static void Garder(PaquetVodka p){
            SousVerrou(p,()=>{if(Actuel(p)==Beaux)Gpt.Atomic(Nom(p),Encoding.ASCII.GetBytes(BeauxAvant));});
        }
        static IniVodka Lire(string file){
            Gpt.Plain(file);
            var ini=new IniVodka(file);
            if(!ini.Existe||ini.Erreur.Length>0)throw new IOException(Langue.L("Les réglages d’image sont illisibles.","The graphics settings cannot be read."));
            return ini;
        }
        // Le texte sans les lignes de ces clés. Le reste ne bouge pas.
        static string Sans(string texte,string[] cles){
            string fin=texte.Contains("\r\n")?"\r\n":"\n";
            return String.Join(fin,texte.Split(new[]{fin},StringSplitOptions.None).Where(l=>{
                string t=l.Trim('\uFEFF',' ','\t');int i=t.IndexOf('=');
                return i<0||t[0]==';'||t[0]=='#'||t[0]=='['||!cles.Contains(t.Substring(0,i).Trim(),StringComparer.OrdinalIgnoreCase);
            }));
        }
        // Ce que dit le fichier en dehors de ces clés, sans son ordre, ses lignes vides ni ses titres : de quoi voir si autre chose a changé.
        static IEnumerable<string> Reste(string texte,string[] cles){
            var l=new List<string>();
            string section="";
            foreach(string brut in Sans(texte,cles).Split('\n')){
                string t=brut.Trim('\uFEFF',' ','\t','\r');
                if(t.Length==0)continue;
                if(t[0]=='['){section=t;continue;}
                int i=t.IndexOf('=');
                l.Add(section+(i<0?t:t.Substring(0,i).TrimEnd()+"="+t.Substring(i+1).TrimStart()));
            }
            return l.OrderBy(s=>s,StringComparer.Ordinal);
        }
        static void Ecrire(PaquetVodka p,byte[] neuf){
            string rate=Langue.L("Le réglage n’a pas pu être enregistré. Ferme le jeu et réessaie.","The setting could not be saved. Close the game and try again.");
            // La copie d’avant, comme pour les autres boutons de la page (C21.Save).
            try{Gpt.Atomic(p.Reglages+".avant-c21",File.ReadAllBytes(p.Reglages));Gpt.Atomic(p.Reglages,neuf);}
            catch(Exception e){Journal.Erreur("Réglages d’image non enregistrés",e);throw new IOException(rate,e);}
            if(!File.ReadAllBytes(p.Reglages).SequenceEqual(neuf))throw new IOException(rate);
        }
        static void SousVerrou(PaquetVodka p,Action quoi){
            bool seul;
            using(var gate=new Mutex(true,"HNH-GPT-session",out seul)){
                if(!seul||LancementVodka.VodkaTourne())throw new IOException(Langue.L("Quitte la partie avant de changer l’image.","Quit the game before changing the graphics."));
                CommunR4.Verifier(p.Dossier);
                quoi();
            }
        }
        internal static int Distance(PaquetVodka p){
            int n;
            return Int32.TryParse((new IniVodka(p.Reglages).Valeur("draw_scale")??"").TrimEnd('%'),out n)?n:100;
        }
        internal static void DistanceNormale(PaquetVodka p){Regler(p,"draw_scale","100%");}
        // Une seule ligne de la section [picture] : le reste du fichier ne bouge pas.
        internal static void Regler(PaquetVodka p,string cle,string valeur){
            SousVerrou(p,()=>{
                var ini=Lire(p.Reglages);
                ini.Poser(cle,valeur);
                Ecrire(p,Encoding.UTF8.GetBytes(ini.Texte()));
            });
        }
        // Choisir le style déjà posé remet toutes ses valeurs ; « Mes réglages » et ce qui a changé en dehors du style restent.
        internal static void Choisir(PaquetVodka p,string nom){
            SousVerrou(p,()=>{
                string avant=Actuel(p);
                if(avant!=Mien)Remettre(p,avant);
                if(nom!=Mien)Poser(p,nom);
            });
        }
        // Les réglages du joueur, à l’octet près si rien d’autre n’a changé depuis ; sinon les seules clés du style.
        static void Remettre(PaquetVodka p,string avant){
            string garde=Garde(p);
            var ini=Lire(p.Reglages);
            var mes=Lire(garde);
            var lignes=Couche(avant,true,"2560x1440");
            // Jusqu’à la 1.11.13, ce style posait aussi la distance d’affichage. Restée à 100 %, elle est au style et repart avec lui ; toute
            // autre valeur, le joueur l’a choisie depuis : elle reste.
            if(avant==Beaux&&(!File.Exists(Nom(p))||File.ReadAllText(Nom(p)).Trim()==BeauxAvant)){
                // Le préréglage public 1.11.12 utilisait 125 %, le suivant 100 %.
                string distance=ini.Valeur("draw_scale");
                if(distance=="100%"||distance=="125%")lignes.Add(Une("draw_scale="+distance,"picture"));
            }
            string[] cles=lignes.Select(l=>l.Cle).ToArray();
            byte[] neuf;
            if(Reste(ini.Texte(),cles).SequenceEqual(Reste(mes.Texte(),cles)))neuf=File.ReadAllBytes(garde);
            else{
                foreach(var l in lignes)if(mes.Valeur(l.Cle)!=null)ini.Poser(l.Cle,mes.Valeur(l.Cle),l.Section);
                neuf=Encoding.UTF8.GetBytes(Sans(ini.Texte(),cles.Where(k=>mes.Valeur(k)==null).ToArray()));
            }
            Ecrire(p,neuf);
            File.Delete(garde);
            if(File.Exists(Nom(p)))File.Delete(Nom(p));
        }
        static void Poser(PaquetVodka p,string nom){
            var ini=Lire(p.Reglages);
            byte[] miens=File.ReadAllBytes(p.Reglages);
            foreach(var l in Couche(nom,ini.Valeur("upscaler")=="dlss",ini.Valeur("resolution")))ini.Poser(l.Cle,l.Valeur,l.Section);
            // La copie d’abord : quoi qu’il arrive ensuite, « Mes réglages » sait revenir.
            Gpt.Atomic(Nom(p),Encoding.ASCII.GetBytes(nom));
            Gpt.Atomic(Garde(p),miens);
            try{Ecrire(p,Encoding.UTF8.GetBytes(ini.Texte()));}
            catch(IOException){
                // Les réglages n’ont pas bougé : aucun style n’est posé, ses deux fichiers repartent.
                if(File.ReadAllBytes(p.Reglages).SequenceEqual(miens)){File.Delete(Garde(p));File.Delete(Nom(p));}
                throw;
            }
        }
    }
}
