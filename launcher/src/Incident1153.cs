// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Diagnostics.Eventing.Reader;
using System.Globalization;
using System.Xml;

namespace Hnh {
    internal static class Incident1153 {
        // Une seule catégorie est retenue. Aucun chemin, identifiant, contenu du
        // journal ou pointeur ne sort de la méthode. Un événement n'établit pas la cause.
        internal static string Classer(string xml,int pid,int code){
            if(pid<=0 || code==0 || string.IsNullOrEmpty(xml) || xml.Length>65536)return null;
            var doc=new XmlDocument{XmlResolver=null};
            using(var sr=new System.IO.StringReader(xml))
            using(var reader=XmlReader.Create(sr,new XmlReaderSettings{DtdProcessing=DtdProcessing.Prohibit,XmlResolver=null}))
                doc.Load(reader);
            string app="",proc="",exception="",module="";
            foreach(XmlElement n in doc.GetElementsByTagName("Data")){
                switch(n.GetAttribute("Name")){
                    case "AppName":app=n.InnerText;break;
                    case "ProcessId":proc=n.InnerText;break;
                    case "ExceptionCode":exception=n.InnerText;break;
                    case "ModuleName":module=n.InnerText;break;
                }
            }
            if(!app.Equals("vodka.exe",StringComparison.OrdinalIgnoreCase))return null;
            uint no,err;
            bool hex=proc.StartsWith("0x",StringComparison.OrdinalIgnoreCase);
            if(!uint.TryParse(hex?proc.Substring(2):proc,hex?NumberStyles.HexNumber:NumberStyles.Integer,CultureInfo.InvariantCulture,out no) || no!=pid)return null;
            if(exception.StartsWith("0x",StringComparison.OrdinalIgnoreCase))exception=exception.Substring(2);
            if(!uint.TryParse(exception,NumberStyles.HexNumber,CultureInfo.InvariantCulture,out err) || err!=unchecked((uint)code))return null;
            switch(module.ToLowerInvariant()){
                case "vodka.exe":return "processus du moteur";
                case "trainer.asi":return "menu Online";
                case "hnh_online.dll":return "module réseau HNH";
                case "nvwgf2umx.dll":case "nvldumdx.dll":case "nvgpucomp64.dll":case "atidxx64.dll":case "amdxx64.dll":case "amdxc64.dll":case "igd12umd64.dll":return "pilote graphique";
                case "d3d12core.dll":case "d3d12.dll":case "dxgi.dll":case "vulkan-1.dll":return "interface graphique";
                case "ntdll.dll":case "kernelbase.dll":case "ucrtbase.dll":return "bibliothèque système";
                default:return "module non classé";
            }
        }
        internal static string Relever(DateTime debut,int pid,int code){
            if(pid<=0 || code==0)return null;
            try{
                var requete=new EventLogQuery("Application",PathType.LogName,
                    "*[System[Provider[@Name='Application Error'] and EventID=1000 and TimeCreated[timediff(@SystemTime) <= 120000]] and EventData[Data[@Name='AppName']='vodka.exe']]"){ReverseDirection=true};
                using(var lecture=new EventLogReader(requete)){
                    for(int i=0;i<8;i++)using(var evt=lecture.ReadEvent(TimeSpan.FromMilliseconds(150))){
                        if(evt==null)break;
                        if(!evt.TimeCreated.HasValue || evt.TimeCreated.Value.ToUniversalTime()<debut)continue;
                        var nom=Classer(evt.ToXml(),pid,code);
                        if(nom!=null)return nom;
                    }
                }
            }catch(Exception){}
            return null;
        }
    }
}
