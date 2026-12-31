// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Threading;
using System.Text;
using System.Reflection;
using System.Collections.Generic;

namespace Hnh {
    static partial class Gpt {
        // Ces chemins et empreintes viennent exclusivement des inventaires signés.
        internal static void Composant(string path,string hash,Func<Stream> contenu){
            InstallVerified(path,hash.ToUpperInvariant(),contenu);
        }
        internal static void RessourcesSalon(string dir,Dictionary<string,string> attendu,Func<string,string> cle){
            if(!Directory.Exists(dir))return;
            foreach(var ligne in attendu){
                string nom=ligne.Key;
                Composant(Path.Combine(dir,nom),ligne.Value,()=>Assembly.GetExecutingAssembly().GetManifestResourceStream(cle(nom)));
            }
        }
        internal static void BibliothequesLocales(string bin){
            if(!Directory.Exists(bin)||!Directory.Exists(SupportDuo)||InstallUnClic.ManqueVc(bin)==null)return;
            var lignes=Encoding.ASCII.GetString(Resource("duo-43r3.sha256")).Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries);
            foreach(string nom in LibsDuo){
                string hash=lignes.Single(l=>l.EndsWith("  "+nom,StringComparison.Ordinal)).Substring(0,64);
                string source=Path.Combine(SupportDuo,nom);
                if(!DetectionLocale.Local(source))throw new IOException("Bibliothèque locale indisponible.");
                Composant(Path.Combine(bin,nom),hash,()=>File.OpenRead(source));
            }
        }
        static void CompleterSolo(string dossier,bool r4,CancellationToken token){
            string bin=Path.Combine(dossier,"VODKA"),baseBin=Path.Combine(Pack(ProfileRoot),"VODKA");
            foreach(string sub in new[]{"cache","avant-test","logs","VODKA"})MakeFolder(Path.Combine(dossier,sub));
            string exe=Path.Combine(bin,"vodka.exe");
            if(!File.Exists(exe))Composant(exe,r4?PaquetPublic.R4:PaquetPublic.R3,()=>File.OpenRead(r4?R4Exe:R3Exe));
            string touches=Path.Combine(bin,"bindings.ini");
            if(!File.Exists(touches)){
                string src=Path.Combine(baseBin,"bindings.ini");Plain(src);
                File.Copy(src,touches,false);
            }
            var rendus=PaquetPublic.ProgrammesR4.Select(l=>l.Substring(66)).ToArray();
            foreach(string ligne in Encoding.ASCII.GetString(Resource("duo-43r3.sha256")).Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries)){
                token.ThrowIfCancellationRequested();
                string nom=ligne.Substring(66);
                if(!nom.StartsWith("D3D12/")&&!nom.StartsWith("shader-replace/")&&!nom.StartsWith("dlss/")&&!nom.StartsWith("fsr/"))continue;
                if(r4&&nom.StartsWith("shader-replace/")&&rendus.Contains(nom.Substring(15)))continue;
                var dest=Path.Combine(bin,nom);
                if(File.Exists(dest))continue;
                string src=Path.Combine(baseBin,nom);
                if(!DetectionLocale.Local(src))throw new IOException("Composant manquant dans le profil de référence.");
                string hash=ligne.Substring(0,64);
                foreach(var alt in Encoding.ASCII.GetString(Resource("duo-rc3-hnh.sha256")).Split(new[]{'\r','\n'},StringSplitOptions.RemoveEmptyEntries))
                    if(alt.Substring(66)==nom && DuoFiles.Hash(src)==alt.Substring(0,64))hash=alt.Substring(0,64);
                Composant(dest,hash,()=>File.OpenRead(src));
            }
            if(r4)InstallR4Shaders(bin);
            var titre=Path.Combine(dossier,"data",Vodka.Titre);
            MakeFolder(titre);
            string ini=Path.Combine(titre,"settings.ini");
            if(!File.Exists(ini))C1927.InitPicture(ini,bin,C1927.Small);
            BibliothequesLocales(bin);
        }
        internal static void JeuLocal(bool nouveau,CancellationToken token){
            string actif=ProfileRoot;
            if(!AssociationLocale.Pret(actif)||GptUpdate.GameActive)return;
            PrepareEngine(actif);
            if(GptUpdate.GameActive)return;
            foreach(var profil in new[]{Root,ProfileS}){
                token.ThrowIfCancellationRequested();
                if(AssociationLocale.Pret(profil))BibliothequesLocales(Path.Combine(Pack(profil),"VODKA"));
            }
            BibliothequesLocales(EngineDir);
            if(!Profils115.Personnel)BibliothequesLocales(Path.GetDirectoryName(ModsGpt.Moteur));
            // Un premier lancement peut préparer le profil de référence. Les installations
            // qui ont déjà joué gardent leur version choisie et sa progression.
            if(nouveau && C1927.Selected()==C1927.Platform){
                if(C1927.Small && CommunR3.Offered)CommunR3.Creer("S");
                else if(!C1927.Small && CommunR4.Offered)CommunR4.Creer("X");
            }
            bool libre;
            using(var gate=new Mutex(true,"HNH-GPT-session",out libre)){
                if(!libre)return;
                try{
                    if(LancementVodka.VodkaTourne()||ProfileRoot!=actif)return;
                    if(CommunR4.Ready&&!Profils115.SoloPersonnel)CompleterSolo(CommunR4.Workspace,true,token);
                    if(CommunR3.Ready)CompleterSolo(CommunR3.Workspace,false,token);
                }finally{gate.ReleaseMutex();}
            }
        }
    }
}
