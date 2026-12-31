// SPDX-License-Identifier: GPL-3.0-or-later
// Exécuté par Test-Association.ps1. Aucun jeu lancé, aucune donnée de partie réelle.
using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading;

static class TestAssociation {
    const BindingFlags Flags = BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public;
    const string Title = "7952987A";
    const string GameFile = "game_scarlett_master.exe";
    static Type gpt, duo, association;
    static string root, small;
    static void Check(bool ok,string why) { if(!ok)throw new InvalidOperationException(why); }
    static void Set(Type type,string field,string value) {
        var f=type.GetField(field,Flags);
        f.SetValue(null,value);
        Check((string)f.GetValue(null)==value,"Isolation impossible pour "+field);
    }
    static object Call(Type t,string name,params object[] args) {
        return t.GetMethod(name,Flags).Invoke(null,args);
    }
    static void Apply(string[] roots,string game=null,string pack=null,CancellationToken cancel=default(CancellationToken)) {
        Call(association,"Appliquer",roots,game,pack,cancel);
    }
    static string Pack(string home) { return Path.Combine(home,"outil","hnh-vodka"); }
    static string Data(string pack) { return Path.Combine(pack,"data",Title); }
    static string Save(string pack) { return Path.Combine(Data(pack),"saves","slot-1","temoin.bin"); }
    static string Storage(string pack) { return Path.Combine(Data(pack),"storage","settings","temoin.xml"); }
    static void Put(string file,string value) {
        Directory.CreateDirectory(Path.GetDirectoryName(file));
        File.WriteAllText(file,value);
    }
    static void Expect(string file,string value) {
        Check(File.Exists(file) && File.ReadAllText(file)==value,"Contenu inattendu de "+file);
    }
    // Seulement l'en-tête reconnu par DuoSetup.Compatible. Pas de code exécutable.
    static string Game(string folder) {
        Directory.CreateDirectory(folder);
        string file=Path.Combine(folder,GameFile);
        using(var writer=new BinaryWriter(File.Open(file,FileMode.CreateNew,FileAccess.Write))) {
            writer.Write((ushort)0x5A4D);
            writer.Seek(60,SeekOrigin.Begin);
            writer.Write(64);
            writer.Write(0x4550);
            writer.Write((ushort)0x8664);
            writer.Write((ushort)0);
            writer.Write(1794606036U);
        }
        Check((bool)Call(duo,"Compatible",file),"En-tête de simulation non reconnu");
        return folder;
    }
    // Copie limitée aux outils. Ni le fichier game-dir.txt, ni les données utilisateur de la base ne sont consultés.
    static void Plain(string file) {
        for(string path=Path.GetFullPath(file);path!=null;path=Path.GetDirectoryName(path))
            Check((File.GetAttributes(path)&FileAttributes.ReparsePoint)==0,"Outil ou dossier redirigé");
    }
    static void Tools(string source,string pack) {
        string from=Path.Combine(source,"VODKA"),to=Path.Combine(pack,"VODKA");
        Directory.CreateDirectory(to);
        foreach(string name in new[]{"vodka.exe","bindings.ini"}){
            Plain(Path.Combine(from,name));
            File.Copy(Path.Combine(from,name),Path.Combine(to,name));
        }
        foreach(string dir in new[]{"D3D12","dlss","fsr","shader-replace"}) {
            string src=Path.Combine(from,dir),dest=Directory.CreateDirectory(Path.Combine(to,dir)).FullName;
            Plain(src);
            foreach(string file in Directory.EnumerateFiles(src)) {
                if(dir!="shader-replace" && !file.EndsWith(".dll",StringComparison.OrdinalIgnoreCase))continue;
                Check((File.GetAttributes(file)&FileAttributes.ReparsePoint)==0,"Outil redirigé");
                File.Copy(file,Path.Combine(dest,Path.GetFileName(file)));
            }
        }
        string nested=Path.Combine("shader-replace","nvidia-od","191ecaed66eea3b1.compute.dxil");
        Plain(Path.Combine(from,nested));
        Directory.CreateDirectory(Path.GetDirectoryName(Path.Combine(to,nested)));
        File.Copy(Path.Combine(from,nested),Path.Combine(to,nested));
        Put(Path.Combine(pack,"BUILD.txt"),"HNH 0.7.6 - test local");
    }
    static Action Preserve(params string[] files) {
        var originals=files.Select(file=>new {FileName=file,Bytes=File.ReadAllBytes(file),Date=File.GetLastWriteTimeUtc(file)}).ToArray();
        return ()=>{
            foreach(var item in originals)
                Check(File.ReadAllBytes(item.FileName).SequenceEqual(item.Bytes) && File.GetLastWriteTimeUtc(item.FileName)==item.Date,
                    "Fichier modifié : "+item.FileName);
        };
    }
    static Action Witness(string game) {
        var original=Preserve(Path.Combine(game,GameFile));
        Func<string[]> entries=()=>Directory.GetFileSystemEntries(game,"*",SearchOption.AllDirectories).OrderBy(f=>f).ToArray();
        var before=entries();
        return ()=>{
            Check(entries().SequenceEqual(before),"Écriture dans le dossier du jeu");
            original();
        };
    }
    static void Empty(string scenario) {
        foreach(string home in new[]{root,small})Check(!Directory.Exists(Pack(home)),scenario+" a créé un profil");
    }
    static void Linked(string expected) {
        foreach(string home in new[]{root,small}) {
            string series=home==root?"X":"S";
            Check((bool)Call(gpt,"Exists",home),"Profil incomplet "+series);
            Check((bool)Call(duo,"Linked",root,series),"Duo non associé "+series);
            string marker=Path.Combine(Pack(home),"game-dir.txt");
            Check(String.Equals(File.ReadAllText(marker).Trim(),expected,StringComparison.OrdinalIgnoreCase),"Mauvaise association "+series);
        }
    }
    static bool Under(string parent,string child) {
        return !String.IsNullOrEmpty(child) && Path.IsPathRooted(child) &&
            Path.GetFullPath(child).StartsWith(Path.GetFullPath(parent).TrimEnd('\\')+"\\",StringComparison.OrdinalIgnoreCase);
    }
    // Inventaire duo-43r3.sha256 limité aux six DLL. Ce processus ne lance pas l'association.
    static readonly string[] CoopDll={
        "D3D12/D3D12Core.dll","dlss/nvngx_dlss.dll","dlss/nvngx_dlssd.dll",
        "fsr/amd_fidelityfx_framegeneration_dx12.dll","fsr/amd_fidelityfx_loader_dx12.dll",
        "fsr/amd_fidelityfx_upscaler_dx12.dll"
    };
    static void CopyCoop(string source) {
        string bin=Path.Combine((string)Call(gpt.Assembly.GetType("Hnh.CoopGpt",true),"get_Root"),"bin");
        Check(Under(root,bin),"Coop hors du profil de test");
        foreach(string name in CoopDll) {
            string from=Path.Combine(source,"VODKA",name),to=Path.Combine(bin,name);
            Plain(from);
            Directory.CreateDirectory(Path.GetDirectoryName(to));
            Plain(Path.GetDirectoryName(to));
            File.Copy(from,to);
        }
    }
    const string Shader="shader-replace/nvidia-od/191ecaed66eea3b1.compute.dxil";
    static void CheckProfileFiles() {
        foreach(string pack in new[]{Pack(root),Pack(small)}) {
            Plain(Path.Combine(Data(pack),"settings.ini"));
            foreach(string name in CoopDll.Concat(new[]{"vodka.exe","bindings.ini",Shader})) {
                string path=Path.Combine(pack,"VODKA",name);
                Plain(path);
                Check(new FileInfo(path).Length>0,"Composant vide : "+path);
            }
        }
    }
    // Processus distincts pour le premier démarrage et la réouverture. Aucune base HNH fournie.
    static void Fresh(string lab,bool reopen) {
        string library=Path.Combine(lab,"Mes titres"),game=Path.Combine(library,"Mon dossier personnalisé");
        string x=Pack(root),s=Pack(small);
        if(!reopen) {
            Empty("Préparation du PC neuf");
            Check(Directory.GetFiles(lab,"*",SearchOption.AllDirectories).Length==CoopDll.Length,"Le PC neuf doit contenir seulement les six DLL");
            Game(game);
        }
        var checkGame=Witness(game);
        var r4=gpt.Assembly.GetType("Hnh.CommunR4",true);
        string solo=(string)Call(r4,"get_Workspace");
        Check(Under(root,solo),"R4 hors du profil de test");
        Action verify=()=>{
            Linked(game);checkGame();
            Expect(Save(x),"partie X");Expect(Storage(x),"options X");
            Expect(Save(s),"partie S");Expect(Storage(s),"options S");
            Expect(Save(solo),"suite R4");
        };
        if(reopen)verify();
        Apply(new[]{library});
        Linked(game);checkGame();
        CheckProfileFiles();
        Call(gpt,"Init");
        Check((bool)Call(gpt.Assembly.GetType("Hnh.C1927",true),"Enter","X"),"Profil X indisponible sur le PC neuf");
        if(!reopen) {
            Put(Save(x),"partie X");Put(Storage(x),"options X");
            Put(Save(s),"partie S");Put(Storage(s),"options S");
            if(!(bool)Call(r4,"get_Ready"))Call(r4,"Creer","X");
            Expect(Save(solo),"partie X");
            Put(Save(solo),"suite R4");
        }
        Check((bool)Call(r4,"get_Ready"),"Profil R4 absent");
        verify();
        Apply(new[]{library});
        verify();
        Console.WriteLine((reopen?"Réouverture":"PC neuf")+" sans base HNH, Duo X/S, jeu intact, R4 et sauvegardes distinctes OK.");
    }
    static void RemoveComponent(string pack,string component) {
        string path=Path.Combine(pack,"VODKA",component);
        Check((pack==Pack(root)||pack==Pack(small)) && Under(Path.Combine(pack,"VODKA"),path),"Composant hors test");
        Plain(path);
        File.Delete(path);
    }
    static void Repair(string lab) {
        string library=Path.Combine(lab,"Mes titres"),game=Game(Path.Combine(library,"Installation personnelle"));
        var checkGame=Witness(game);
        string x=Pack(root),s=Pack(small);
        Empty("Préparation des profils orphelins");
        Put(Save(x),"ancienne partie X");Put(Storage(x),"ancien stockage X");
        Put(Save(s),"ancienne partie S");Put(Storage(s),"ancien stockage S");
        var saves=Preserve(Save(x),Storage(x),Save(s),Storage(s));
        Action apply=()=>{
            Apply(new[]{library});
            Linked(game);checkGame();saves();
            CheckProfileFiles();
        };
        // Il ne reste que les données de chaque joueur. Aucune installation HNH, aucun repère.
        apply();
        string sx=Path.Combine(Data(x),"settings.ini"),ss=Path.Combine(Data(s),"settings.ini");
        string bindings=Path.Combine(x,"VODKA","bindings.ini"),cache=Path.Combine(s,"cache","temoin.bin");
        string defaultsX=File.ReadAllText(sx),defaultsS=File.ReadAllText(ss);
        Check(defaultsX.Contains("2560x1440")&&defaultsS.Contains("1920x1080"),"Réglages initiaux X/S inadaptés");
        Put(sx,defaultsX.Replace("2560x1440","3840x2160")+"\r\n;préférences du joueur X\r\n");
        Put(ss,defaultsS.Replace("1920x1080","2560x1440")+"\r\n;préférences du joueur S\r\n");
        File.AppendAllText(bindings,"\r\n# touches personnalisées\r\n");
        Put(cache,"cache S");
        string selected=Path.Combine(root,"profil.txt");
        Put(selected,"S");
        Set(gpt,"ProfileRoot",small);
        var preferences=Preserve(sx,ss,bindings,selected,cache);
        // Les deux moteurs et repères existent. Une dépendance manquante doit quand même être réparée.
        RemoveComponent(x,CoopDll[0]);
        RemoveComponent(s,Shader);
        apply();preferences();
        RemoveComponent(x,"vodka.exe");
        RemoveComponent(s,"bindings.ini");
        apply();preferences();

        string old=game,moved=Path.Combine(library,"Installation déplacée");
        Check(Under(lab,library)&&Under(library,old)&&Under(library,moved),"Déplacement hors test");
        Plain(old);
        Directory.Move(old,moved);
        game=moved;checkGame=Witness(game);
        apply();preferences();
        string mx=Path.Combine(x,"game-dir.txt"),ms=Path.Combine(s,"game-dir.txt");
        var markers=Preserve(mx,ms);
        Action previousPaths=()=>{
            Check(!Directory.Exists(old),"Ancien chemin recréé");
            foreach(string pack in new[]{x,s}) {
                var previous=Directory.GetFiles(pack,"game-dir.txt.avant-*");
                Check(previous.Length==1,"Ancien chemin non conservé ou dupliqué");
                Check(File.ReadAllText(previous[0]).Trim()==old,"Ancien chemin altéré");
            }
        };
        previousPaths();
        apply();preferences();markers();previousPaths();
        Check((string)gpt.GetField("ProfileRoot",Flags).GetValue(null)==small,"La réparation a changé le profil actif");
        Console.WriteLine("Profils X/S orphelins, réparation des outils et jeu déplacé OK. Sauvegardes, préférences et cache préservés.");
    }
    // Vérifie la commande préparée sans démarrer le moteur ni charger le menu.
    static void CheckMods() {
        var a=gpt.Assembly;
        var r4=a.GetType("Hnh.CommunR4",true);
        var mods=a.GetType("Hnh.ModsGpt",true);
        var kit=a.GetType("Hnh.KitMods",true);
        Call(gpt,"Init");
        Check((bool)Call(a.GetType("Hnh.C1927",true),"Enter","X"),"Entrée dans le profil X");
        string solo=(string)Call(r4,"get_Workspace"),folder=(string)Call(mods,"get_Dossier");
        Check(Under(root,solo) && Under(root,folder) && !Under(solo,folder)
            && !Under(folder,solo) && solo!=folder,"Dossiers de test R4 et mods");
        if(!(bool)Call(r4,"get_Ready"))Call(r4,"Creer","X");
        string original=Save(solo);
        Put(original,"R4 avant mods");
        Plain(original);
        Call(kit,"Installer");
        Check((bool)Call(kit,"get_Pret"),"Installation du kit de mods");
        string menu=Path.Combine(folder,"menu");
        string trainer=Path.Combine(menu,"shvi","plugins","trainer.asi");
        Plain(trainer);
        byte[] intact=File.ReadAllBytes(trainer);
        Check(intact.Length>0,"Menu vide");
        File.WriteAllBytes(trainer,new byte[]{1,2,3});
        Call(kit,"Installer");
        Check((bool)Call(kit,"get_Pret") && File.ReadAllBytes(trainer).SequenceEqual(intact),"Réparation du menu");
        Call(mods,"Allumer",true);
        Call(mods,"Choisir","player.god",true);
        Func<string> prepare=()=>{
            var command=(System.Diagnostics.ProcessStartInfo)Call(kit,"Preparer");
                Call(r4,"ControlerSolo",command);
            var env=command.EnvironmentVariables;
            string data=env["LARP_DATA_DIR"],cache=env["LARP_CACHE_DIR"];
            Check(Under(folder,data) && Under(folder,cache) && !String.Equals(data,cache,StringComparison.OrdinalIgnoreCase),"Isolation des données et du cache des mods");
            Check(String.Equals(env["LARP_HNH_MENU_MODS"],menu,StringComparison.OrdinalIgnoreCase),"Chemin du menu des mods");
            foreach(string v in new[]{"HNH_MONDE_PARTAGE","HNH_COMBAT_VISIBLE","HNH_JOUEURS_CARTE","HNH_JALON"})
                Check(env[v]==null,"Variable Online donnée au solo : "+v);
            string copy=Path.Combine(data,Title,"saves","slot-1","temoin.bin");
            Plain(copy);
            return copy;
        };
        string modded=prepare();
        Expect(modded,"R4 avant mods");
        Expect(original,"R4 avant mods");
        Put(modded,"progression avec mods");
        Expect(original,"R4 avant mods");
        Put(original,"progression solo suivante");
        Call(mods,"Choisir","recopier",false);
        Expect(prepare(),"progression avec mods");
        Expect(original,"progression solo suivante");
        Call(mods,"Choisir","recopier",true);
        Expect(prepare(),"progression solo suivante");
        Expect(original,"progression solo suivante");
        foreach(string home in new[]{root,small})Expect(Save(Pack(home)),"progression HNH");
        Console.WriteLine("Mods hors ligne, réparation, commande isolée, reprise et recopie explicite OK. Aucun jeu lancé.");
    }
    static readonly string[] Choices={"choix","complet","lie","explicite"};
    static void TwoGames(string mode,string lab,string pack) {
        string a=Game(Path.Combine(lab,"Jeu A")),b=Game(Path.Combine(lab,"Jeu B"));
        bool linked=mode=="lie"||mode=="explicite";
        if(mode=="complet") {
            Directory.CreateDirectory(Path.Combine(b,"data"));
            Directory.CreateDirectory(Path.Combine(b,"pack"));
        }
        if(linked) {
            Put(Path.Combine(pack,"game-dir.txt"),b);
            Put(Save(pack),"partie liée à B");
            Put(Storage(pack),"stockage lié à B");
        }
        var checkA=Witness(a);var checkB=Witness(b);
        string expected=mode=="complet"||mode=="lie"?b:a;
        // À égalité B est énuméré en premier. Un choix explicite prime sur le repère de la base.
        string[] candidates=mode=="choix"?new[]{b,a,pack}:new[]{a,b,pack};
        if(mode=="explicite")Apply(candidates,a,pack);
        else Apply(candidates);
        Linked(expected);checkA();checkB();
        foreach(string target in new[]{Pack(root),Pack(small)}) {
            if(mode=="lie") {
                Expect(Save(target),"partie liée à B");Expect(Storage(target),"stockage lié à B");
            } else if(mode=="explicite") {
                Check(!File.Exists(Save(target))&&!File.Exists(Storage(target)),"La partie de B a été importée pour A");
            }
        }
        Put(Save(Pack(root)),"ancienne X");Put(Save(Pack(small)),"ancienne S");
        var unchanged=Preserve(Save(Pack(root)),Save(Pack(small)));
        foreach(var order in new[]{candidates.Reverse().ToArray(),candidates}) {
            Apply(order);
            Linked(expected);checkA();checkB();unchanged();
            if(linked) {
                Expect(Path.Combine(pack,"game-dir.txt"),b);
                Expect(Save(pack),"partie liée à B");Expect(Storage(pack),"stockage lié à B");
            }
        }
        Console.WriteLine(mode+" OK, deux jeux, Duo X/S sur "+Path.GetFileName(expected)+", progression conservée.");
    }
    static void Run(string mode,string lab,string source) {
        string install=Path.Combine(lab,"GTA6-PC"),pack=Pack(install),x=Pack(root),s=Pack(small);
        string[] roots={install};
        Tools(source,pack);
        if(Choices.Contains(mode)) {
            TwoGames(mode,lab,pack);
            return;
        }
        if(mode=="auto") {
            Apply(roots);
            Empty("Jeu absent");
            Put(Path.Combine(install,"jeu",GameFile),"incompatible");
            Apply(roots);
            Empty("Faux exécutable");
            File.Delete(Path.Combine(install,"jeu",GameFile));
        }
        string game=Game(Path.Combine(install,"jeu"));
        var checkGame=Witness(game);
        Put(Save(pack),"progression HNH");
        Put(Storage(pack),"stockage HNH");
        if(mode=="auto") {
            try { Apply(roots,null,null,new CancellationToken(true)); }
            catch(TargetInvocationException ex) when(ex.InnerException is OperationCanceledException) {}
            Empty("Annulation");
            string bad=Path.Combine(lab,"Base invalide");
            Put(Path.Combine(bad,"VODKA","vodka.exe"),"moteur inconnu");
            Put(Path.Combine(bad,"BUILD.txt"),"test invalide");
            try { Apply(new[]{bad,game},game,bad); }
            catch(TargetInvocationException ex) when(ex.InnerException is IOException || ex.InnerException is InvalidDataException) {}
            Empty("Base invalide");
            Apply(roots);
            Linked(game);
            foreach(string copy in new[]{x,s}){
                Expect(Save(copy),"progression HNH");
                Expect(Storage(copy),"stockage HNH");
            }
        } else {
            // Le joueur avait déjà un profil X avant la mise à jour.
            Call(gpt,"CreateProfile",pack,root,game);
            Put(Save(x),"ancienne partie X");
            Put(Storage(x),"ancien stockage X");
            string existing=Path.Combine(Data(x),"settings.ini");
            File.AppendAllText(existing,"\r\n;préférence personnelle\r\n");
            string initial=File.ReadAllText(existing);
            Apply(roots);
            Linked(game);
            Expect(existing,initial);
            Expect(Save(x),"ancienne partie X");
            Expect(Storage(x),"ancien stockage X");
            Expect(Save(s),"ancienne partie X");
            Expect(Storage(s),"ancien stockage X");
        }
        if(mode=="auto")CheckMods();
        string active=Path.Combine(root,"profil.txt");
        Put(active,"S");
        Set(gpt,"ProfileRoot",small);
        Put(Save(x),"X après association");Put(Storage(x),"options X");
        Put(Save(s),"S après association");Put(Storage(s),"options S");
        string settings=Path.Combine(Data(s),"settings.ini");
        File.AppendAllText(settings,"\r\n;préférence S\r\n");
        string before=File.ReadAllText(settings);
        string marker=Path.Combine(s,"game-dir.txt"),link=File.ReadAllText(marker);
        string cache=Path.Combine(x,"cache","temoin.bin");
        Put(cache,"cache X");
        for(int i=0;i<2;i++){
            Apply(roots);
            Linked(game);checkGame();
            Expect(Save(x),"X après association");Expect(Save(s),"S après association");
            Expect(Save(pack),"progression HNH");Expect(Storage(pack),"stockage HNH");
        }
        Expect(active,"S");Expect(marker,link);
        Check((string)gpt.GetField("ProfileRoot",Flags).GetValue(null)==small,"La console active a changé");
        Expect(settings,before);Expect(cache,"cache X");
        Expect(Save(x),"X après association");Expect(Storage(x),"options X");
        Expect(Save(s),"S après association");Expect(Storage(s),"options S");
        Expect(Save(pack),"progression HNH");Expect(Storage(pack),"stockage HNH");
        Check(!File.Exists(Path.Combine(pack,"game-dir.txt")),"La base HNH source a été modifiée");
        Console.WriteLine(mode+" OK, jeu commun X/S, Duo, sauvegardes et réglages indépendants préservés.");
    }
    [STAThread] static int Main(string[] args) {
        try {
            string mode=args[2];
            bool prepare=mode=="copie-coop"||mode=="copie-secours";
            bool staged=mode=="neuf"||mode=="reouverture"||mode=="secours";
            Check(mode=="auto"||Choices.Contains(mode)||mode=="ancien"||prepare||staged,"Scénario inconnu");
            string folder=mode=="reouverture"||mode=="copie-coop"?"neuf":mode=="copie-secours"?"secours":mode;
            string lab=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,folder);
            if(staged)Plain(lab);
            else Check(!Directory.Exists(lab),"Dossier d'essai occupé");
            root=Path.Combine(lab,"profil");small=Path.Combine(root,"Series-S");
            if(staged)Plain(root);
            else Directory.CreateDirectory(root);
            Environment.SetEnvironmentVariable("HNH_GPT_DONNEES",Path.Combine(lab,"preferences"));
            var a=Assembly.LoadFile(Path.GetFullPath(args[0]));
            gpt=a.GetType("Hnh.Gpt",true);duo=a.GetType("Hnh.DuoSetup",true);
            association=a.GetType("Hnh.AssociationLocale",true);
            var u=a.GetType("Hnh.GptUpdate",true);
            Set(gpt,"Root",root);Set(gpt,"ProfileS",small);Set(gpt,"ProfileRoot",root);
            Set(gpt,"HnhSaves",Path.Combine(lab,"ancienne-base","saves"));
            Set(u,"Root",root);Set(u,"Installed",Path.Combine(root,"HNH GPT Launcher.exe"));
            Set(u,"Area",Path.Combine(root,".hnh-gpt-update"));
            if(prepare)CopyCoop(Path.GetFullPath(args[1]));
            else if(mode=="secours")Repair(lab);
            else if(staged)Fresh(lab,mode=="reouverture");
            else Run(mode,lab,Path.GetFullPath(args[1]));
            return 0;
        }catch(Exception e){Console.Error.WriteLine(e.GetBaseException());return 1;}
    }
}
