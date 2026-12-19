using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text.RegularExpressions;

namespace Hnh {
    // At session close only. No timer, polling, file write or work item on the render path.
    // The engine reports weights and wait time on one line and rounded per-frame
    // ranges on the next. Match only this source, within a single reporting tick.
    internal sealed class Flux29 {
        const string Target="larp_gpu::heapfeed::direct: ";
        const string Stamp="yyyy-MM-dd'T'HH:mm:ss.ffffff'Z'";
        const long Limit=9007199254740991L;
        static readonly CultureInfo Inv=CultureInfo.InvariantCulture;
        static readonly Regex Begin=new Regex(
            @"\Ahnh feed reveil \(LARP_HNH_FEED_REVEIL\) direct writes mode=Hybrid frames=([0-9]{1,6})(?:\.0+)? waits=[0-9]+ wait_ns=([0-9]{1,15}) max_ns=[0-9]+ over_300us=[0-9]+ timeout_or_fallback=[0-9]+\z",
            RegexOptions.CultureInvariant,TimeSpan.FromMilliseconds(100));
        static readonly Regex End=new Regex(
            @"\Athe fed graphics heap written in place \(LARP_HEAP_DIRECT=1\) per frame: ([0-9]{1,9}) ranges \([0-9.]+ MB\); queued instead, a copy into the stripe still pending ([0-9]{1,9})\.([0-9]) \([0-9.]+ MB\), the stripe seen by a submission in flight ([0-9]{1,9})\.([0-9]) \([0-9.]+ MB\); [0-9.]+ % in place\z",
            RegexOptions.CultureInvariant,TimeSpan.FromMilliseconds(100));
        long frames,waitNs,started,ended,rows,accepted,ns,copy,flight,direct,seen;
        bool invalid;
        static long V(Match m,int i){return long.Parse(m.Groups[i].Value,NumberStyles.None,Inv);}
        internal void Add(string line){
            if(invalid)return;
            int k=line.IndexOf(Target,StringComparison.Ordinal);
            if(k<0)return;
            if(line.Length>1024 || k<28){started=0;return;}
            DateTime stamp;
            if(!DateTime.TryParseExact(line.Substring(0,27),Stamp,Inv,DateTimeStyles.None,out stamp)){started=0;return;}
            string text=line.Substring(k+Target.Length).TrimEnd();
            try{
                if(text.StartsWith("hnh feed reveil ",StringComparison.Ordinal)){
                    started=0;
                    var m=Begin.Match(text);
                    if(!m.Success)return;
                    seen++;
                    frames=V(m,1);waitNs=V(m,2);
                    if(frames>0 && stamp.Ticks>ended)started=stamp.Ticks;
                    return;
                }
                if(started==0 || !text.StartsWith("the fed graphics heap written in place ",StringComparison.Ordinal))return;
                var gap=stamp.Ticks-started;
                started=0;
                if(gap<0||gap>=TimeSpan.TicksPerMillisecond*100)return;
                var v=End.Match(text);
                if(!v.Success)return;
                checked {
                    direct+=frames*V(v,1);
                    copy+=frames*(10*V(v,2)+V(v,3));
                    flight+=frames*(10*V(v,4)+V(v,5));
                    accepted+=frames;
                    ns+=waitNs;
                    rows++;
                }
                ended=stamp.Ticks;
                if(direct>Limit||copy>Limit||flight>Limit||accepted>Limit||ns>Limit)invalid=true;
            }catch(OverflowException){invalid=true;}
             catch(RegexMatchTimeoutException){invalid=true;}
        }
        internal IEnumerable<string> Save(){
            if(invalid||accepted<=0)yield break;
            yield return "pc29_io_frames="+accepted.ToString(Inv);
            yield return "pc29_io_ns="+ns.ToString(Inv);
            yield return "pc29_io_copy10="+copy.ToString(Inv);
            yield return "pc29_io_flight10="+flight.ToString(Inv);
            yield return "pc29_io_direct="+direct.ToString(Inv);
            yield return "pc29_io_samples="+rows.ToString(Inv);
            yield return "pc29_io_announced="+seen.ToString(Inv);
        }
    }
}
