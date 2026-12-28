using System;
using System.IO;

namespace Hnh {
    static partial class Gpt {
        // Le moteur vient du launcher signé et les bibliothèques restent locales.
        internal static void InstallProfileTools(string local,string bin,bool commun=false,bool pc43=false,bool r3=false,bool r4=false) {
            if(r4){
                InstallR4();
                InstallVerified(Path.Combine(bin,"vodka.exe"),PaquetPublic.R4,()=>File.OpenRead(R4Exe));
            }else if(r3)CommunR3.Extraire(bin);
            else if(pc43)Commun43.Extraire(bin);
            else if(commun)Commun42.Extraire(bin);
            else InstallVerified(Path.Combine(bin,"vodka.exe"),LabHash,()=>File.OpenRead(LabExe));
            InstallVerified(Path.Combine(bin,"D3D12","D3D12Core.dll"),CoreHash,()=>File.OpenRead(CoreFile));
            foreach(var name in new[]{"dlss","fsr","shader-replace"}) {
                string path=Path.Combine(local,name),copy=Path.Combine(bin,name);
                if(Directory.Exists(path))CloneTools(path,copy);
                else if(name=="shader-replace")throw new IOException("Composants HNH introuvables.");
                else Directory.CreateDirectory(copy);
            }
            if(r4)InstallR4Shaders(bin);
            var bindings=Path.Combine(local,"bindings.ini");
            Plain(bindings);
            File.Copy(bindings,Path.Combine(bin,"bindings.ini"));
        }
    }
}
