using System;
using System.IO;

namespace Hnh {
    static partial class Gpt {
        // Le moteur vient du launcher signé et les bibliothèques restent locales.
        internal static void InstallProfileTools(string local,string bin,bool commun=false) {
            if(commun)Commun42.Extraire(bin);
            else InstallVerified(Path.Combine(bin,"vodka.exe"),LabHash,()=>File.OpenRead(LabExe));
            InstallVerified(Path.Combine(bin,"D3D12","D3D12Core.dll"),CoreHash,()=>File.OpenRead(CoreFile));
            foreach(var name in new[]{"dlss","fsr","shader-replace"}) {
                string path=Path.Combine(local,name),copy=Path.Combine(bin,name);
                if(Directory.Exists(path))CloneTools(path,copy);
                else if(name=="shader-replace")throw new IOException("Composants HNH introuvables.");
                else Directory.CreateDirectory(copy);
            }
            var bindings=Path.Combine(local,"bindings.ini");
            Plain(bindings);
            File.Copy(bindings,Path.Combine(bin,"bindings.ini"));
        }
    }
}
