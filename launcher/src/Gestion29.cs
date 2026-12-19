using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;

namespace Hnh {
    // One streaming pass at session close. Retain only fixed counters and
    // policy markers. Missing samples and resets never become artificial zeros.
    internal sealed class Gestion29 {
        sealed class Serie {
            readonly string marker;
            readonly string[] keys;
            long[] last;
            bool invalid;
            internal Serie(string title,params string[] names){marker=title;keys=names;}
            internal void Add(string line){
                int p=line.IndexOf(marker,StringComparison.Ordinal);
                if(invalid || p<0)return;
                if(line.Length>4096){invalid=true;return;}
                var values=Enumerable.Repeat(-1L,keys.Length).ToArray();
                foreach(string part in line.Substring(p+marker.Length).Split(' ','\t')){
                    int eq=part.IndexOf('=');
                    if(eq<1)continue;
                    int i=Array.IndexOf(keys,part.Substring(0,eq));
                    if(i<0)continue;
                    long v;
                    if(values[i]!=-1 || !long.TryParse(part.Substring(eq+1),NumberStyles.None,CultureInfo.InvariantCulture,out v)
                        ||v>9007199254740991L || (last!=null && last[i]>v)){invalid=true;return;}
                    values[i]=v;
                }
                if(values.Any(x=>x<0)){invalid=true;return;}
                if(marker.StartsWith("hnh c29 route ",StringComparison.Ordinal) && values[1]>values[0]){invalid=true;return;}
                last=values;
            }
            internal IEnumerable<string> Save(string name){
                if(invalid || last==null)yield break;
                if(name=="stream" && (last[0]==0 || last[1]+last[2]>last[0]))yield break;
                if(name.StartsWith("route_",StringComparison.Ordinal) && (last[0]==0 || last[1]>last[0]))yield break;
                for(int i=0;i<keys.Length;i++)
                    yield return "pc29_"+name+"_"+keys[i]+"="+last[i].ToString(CultureInfo.InvariantCulture);
            }
        }
        internal static readonly string[] Lanes={"upload","return","storage","dispatch"};
        readonly Serie[] counters=Lanes.Select(k=>new Serie("hnh c29 route cumulative lane="+k.ToUpperInvariant()+" ","seen","avoided")).ToArray();
        readonly Flux29 io=new Flux29();
        readonly Serie card=new Serie("card memory summary ","moved","moved_mb","dropped","no_room");
        readonly Serie stream=new Serie("hnh c29 stream cumulative ","scans","calm","busy","skipped_heap_visits","prepared","prepared_bytes");
        readonly Serie index=new Serie("hnh c29 index cumulative ","small","medium","normal","edge","oversize");
        readonly HashSet<string> memory=new HashSet<string>(StringComparer.Ordinal);
        static readonly string[] mem={"hnh c25 texture ledger=fifo","hnh c25 texture ledger=reference","hnh c25 upload batch=local","hnh c25 upload batch=heap"};
        IEnumerable<string> Read(IEnumerable<string> lines){
            foreach(string l in lines){
                io.Add(l);
                if(l.Contains("card memory summary "))card.Add(l);
                if(l.Contains("hnh c25 "))foreach(var k in mem)if(l.EndsWith(k,StringComparison.Ordinal))memory.Add(k);
                if(l.Contains("hnh c29 ")){stream.Add(l);index.Add(l);
                    if(l.Contains("hnh c29 route cumulative "))foreach(var counter in counters)counter.Add(l);
                    yield return l;}
                else if(l.Contains("hnh c26 submission policy=")||l.Contains("hnh c27 applied="))yield return l;
            }
        }
        internal static string[] Analyse(IEnumerable<string> lines,string version="1929"){
            var s=new Gestion29();
            string actual=C1929.Observed(s.Read(lines));
            var meta=new List<string>{"memoire_vue"+version+"="+C1925.Observed(s.memory),"envoi_vue"+version+"="+actual};
            meta.AddRange(s.io.Save());
            meta.AddRange(s.card.Save("card"));
            if(actual=="pc-stream")meta.AddRange(s.stream.Save("stream"));
            if(actual=="pc-index")meta.AddRange(s.index.Save("index"));
            for(int i=0;i<Lanes.Length;i++)
                if(actual=="pc-flow"||actual=="pc-"+Lanes[i])
                    meta.AddRange(s.counters[i].Save("route_"+Lanes[i]));
            return meta.ToArray();
        }
    }
}
