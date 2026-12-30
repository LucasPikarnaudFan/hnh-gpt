// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Reflection;
using System.Diagnostics;
using System.Collections.Generic;
using System.Threading;

internal static class TestDemarrage {
    const BindingFlags S=BindingFlags.NonPublic|BindingFlags.Public|BindingFlags.Static;
    static Type t;
    static int n;
    static object Appel(string nom,params object[] args){
        return t.GetMethods(S).Single(m=>m.Name==nom&&m.GetParameters().Length==args.Length).Invoke(null,args);
    }
    static void Ok(bool bon,string quoi){if(!bon)throw new Exception(quoi);n++;}
    static void Binaire(string dossier,int variante){
        Directory.CreateDirectory(dossier);
        using(var f=new BinaryWriter(File.Create(Path.Combine(dossier,"game_scarlett_master.exe")))){
            f.Write((ushort)0x5a4d);f.Seek(60,SeekOrigin.Begin);f.Write(128);
            f.Seek(128,SeekOrigin.Begin);f.Write(0x4550);f.Write((ushort)0x8664);
            f.Write((ushort)0);f.Write((uint)1794606036);f.Write(variante);
        }
    }
    static string Entete(string site){return "larp: unhandled exception 0x80000003 at larp-image-123ABC.dll+0x"+site+"\r\n";}
    static void Tester(string[] args){
        var a=Assembly.LoadFile(Path.GetFullPath(args[0]));
        t=a.GetType("Hnh.DemarrageJeu",true);
        var racine=AppDomain.CurrentDomain.BaseDirectory;
        string vide=Path.Combine(racine,"incomplet"),complet=Path.Combine(racine,"copie valide"),autre=Path.Combine(racine,"autre");
        var tailles=(Dictionary<string,long>)t.GetField("Archives",S).GetValue(null);
        if(args.Length>1)Ok((string)Appel("Manquant",args[1],true)=="","Inventaire de référence");
        // Seulement dans cette instance du test, réduire la taille des fichiers factices.
        var noms=tailles.Keys.ToArray();
        foreach(var nom in noms)tailles[nom]=2;
        Binaire(vide,1);Binaire(complet,1);Binaire(autre,2);
        foreach(var dossier in new[]{complet,autre})
            foreach(var nom in noms){
                string file=Path.Combine(dossier,nom);
                Directory.CreateDirectory(Path.GetDirectoryName(file));
                File.WriteAllBytes(file,new byte[]{1,2});
            }
        Ok((string)Appel("Manquant",vide,false)=="appdata0.rpf","Jeu incomplet");
        Ok((string)Appel("Resoudre",vide,new[]{autre,complet},false)==complet,"Copie complète avec EXE identique");
        Ok((string)Appel("Resoudre",complet,new string[0],false)==complet,"Jeu conservé");
        bool refuse=false;
        try{Appel("Resoudre",vide,new[]{autre},false);}catch(TargetInvocationException ex){refuse=ex.InnerException is IOException&&ex.InnerException.Message.Contains("appdata0.rpf");}
        Ok(refuse,"Autre exécutable refusé");
        foreach(var nom in noms){
            var file=Path.Combine(autre,nom);
            File.WriteAllBytes(file,new byte[0]);
            Ok((string)Appel("Manquant",autre,false)==nom,"Fichier vide "+nom);
            File.WriteAllBytes(file,new byte[]{1});
            Ok((string)Appel("Manquant",autre,true)==nom,"Longueur "+nom);
            File.WriteAllBytes(file,new byte[]{1,2});
        }
        var cmd=new ProcessStartInfo();
        cmd.EnvironmentVariables["LARP_GAME_DIR"]=complet;
        cmd.Arguments="run \""+Path.Combine(complet,"game_scarlett_master.exe")+"\" --execute --console series-s";
        Ok(!(bool)Appel("Verifier",cmd,false),"Pas de modification sur jeu sain");
        foreach(var site in new[]{"2215c35","23cf683","2219650","247af2d","2237178","2237320","3e42541","1ce6e13","29defb1"}){
            Ok((string)Appel("Offset",Entete("0"+site.ToUpperInvariant()))==site,"Offset "+site);
            Ok(((string)Appel("Message",site)).Contains("+0x"+site),"Retour "+site);
        }
        string err=Entete("2215c35");
        foreach(string log in new[]{"",err.Replace("unhandled","first-chance"),err.Replace("larp-image-","autre-"),err.Replace("80000003","c0000005"),err+err.Replace("80000003","c0000005"),"  #1 "+err})
            Ok((string)Appel("Offset",log)=="","Pas de faux positif");
        string data=Path.Combine(racine,"profil"),titre=Path.Combine(data,"7952987A");
        Directory.CreateDirectory(titre);
        var h=DateTime.UtcNow;
        File.WriteAllText(Path.Combine(titre,"crashes.log"),"unix time "+DateTimeOffset.UtcNow.ToUnixTimeSeconds()+", process 452\r\n"+err);
        Ok((string)Appel("Dernier",vide,data,452,h)=="2215c35","Journal du processus");
        Ok((string)Appel("Dernier",vide,data,453,h)=="","Autre processus ignoré");
        Ok((string)Appel("Dernier",vide,data,452,h.AddSeconds(3))=="","Ancienne session ignorée");
        File.WriteAllText(Path.Combine(vide,"play.log.err"),new string('x',320000)+"\n"+Entete("2219650"));
        Ok((string)Appel("Dernier",vide,data,452,h)=="2219650","Priorité au journal de la session");
        foreach(string s in new[]{"2215c35","23cf683"}){
            Ok(!(bool)Appel("Reprise",cmd,s,TimeSpan.FromSeconds(7)),"Trop tôt");
            Ok((bool)Appel("Reprise",cmd,s,TimeSpan.FromSeconds(46)),"Chargement");
            Ok(!(bool)Appel("Reprise",cmd,s,TimeSpan.FromMinutes(8)),"Partie longue");
        }
        foreach(string s in new[]{"","123","1ce6e13","2237178"})Ok(!(bool)Appel("Reprise",cmd,s,TimeSpan.FromSeconds(40)),"Aucune relance injustifiée "+s);
        foreach(string s in new[]{"2219650","247af2d"}){
            Ok((bool)Appel("Reprise",cmd,s,TimeSpan.FromSeconds(23)),"Repli de rendu");
            Ok(cmd.EnvironmentVariables["LARP_RESOLUTION"]=="1920x1080"&&cmd.EnvironmentVariables["LARP_UPSCALER_SCALE"]=="quality"&&cmd.EnvironmentVariables["LARP_FRAME_GENERATION"]=="off","Réglages temporaires");
        }
        int point=unchecked((int)0x80000003);
        foreach(int premier in new[]{0,point,41,unchecked((int)0xc0000005)})foreach(bool autorise in new[]{false,true}){
            int tentatives=0,appels=0;
            Func<bool,int> jeu=bis=>{
                if(bis!=(tentatives==1))throw new Exception("Cycle de lancement incorrect");
                tentatives++;
                return premier;
            };
            Func<bool> reponse=()=>{appels++;return autorise;};
            Ok((int)Appel("AvecReprise",jeu,reponse)==premier,"Fin conservée");
            Ok(tentatives==((premier==point&&autorise)?2:1)&&appels==(premier==point?1:0),"Relance bornée");
        }
        Func<bool,int> succes=bis=>bis?0:point;
        Ok((int)Appel("AvecReprise",succes,(Func<bool>)(()=>true))==0,"Reprise réussie");
        var ordre=Path.Combine(racine,"ordre.json");
        File.WriteAllText(ordre,"{}");
        string sha=(string)a.GetType("Hnh.Hachage",true).GetMethods(S).Single(m=>m.Name=="Fichier"&&m.GetParameters().Length==3).Invoke(null,new object[]{ordre,null,CancellationToken.None});
        Ok((bool)Appel("MemeOrdre",ordre,sha),"Invitation en attente");
        File.WriteAllText(ordre,"[]");
        Ok(!(bool)Appel("MemeOrdre",ordre,sha),"Invitation modifiée");
        Ok(!(bool)Appel("MemeOrdre",ordre+".absent",sha),"Invitation déjà consommée");
        Console.WriteLine(n+" contrôles de démarrage OK, aucun jeu lancé.");
    }
    [STAThread] static int Main(string[] args){
        try{Tester(args);return 0;}
        catch(Exception e){Console.WriteLine(e.GetBaseException());return 2;}
    }
}
