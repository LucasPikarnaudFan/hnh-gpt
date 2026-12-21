// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Text;
namespace Hnh {
 // A lossless clipboard representation of an existing compact ticket.
 // The relay sees its original ASCII ticket. No lookup service or ID storage.
 internal static class Invitation43 {
  const string Alphabet="ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
  const string Internet="HNH10.c.", Local="HNH9.c.";
  const int First=0x4e00, Mask=16383;
  internal static string Short(string ticket){
   if(ticket==null||ticket.Length>1800)return ticket;
   bool net=ticket.StartsWith(Internet,StringComparison.Ordinal);
   if(!net&&!ticket.StartsWith(Local,StringComparison.Ordinal))return ticket;
   int offset=net?Internet.Length:Local.Length;
   if(ticket.Length-offset<10)return ticket;
   var result=new StringBuilder(net?"D43I":"D43L");
   result.Append((char)('0'+(ticket.Length-offset)%7));
   int bits=0,v=0;
   for(int i=offset;i<ticket.Length;i++){
    int c=Alphabet.IndexOf(ticket[i]);if(c<0)return ticket;
    v=(v<<6)|c;bits+=6;
    if(bits>=14){
     bits-=14;result.Append((char)(First+((v>>bits)&Mask)));
     v&=(1<<bits)-1;
    }
   }
   if(bits>0)result.Append((char)(First+(v<<(14-bits))));
   return result.ToString();
  }
  internal static string Expand(string code){
   if(code==null||!code.StartsWith("D43",StringComparison.Ordinal))return code;
   if(code.Length<10||code.Length>775||(code[3]!='I'&&code[3]!='L')||code[4]<'0'||code[4]>'6')return "";
   int tail=code[4]-'0';
   int count=(code.Length-5-(tail*6+13)/14);
   if(count<0||count%3!=0)return "";
   int n=count/3*7+tail;
   string prefix=code[3]=='I'?Internet:Local;
   if(n<10||prefix.Length+n>1800)return "";
   var result=new StringBuilder(prefix);
   int bits=0,v=0;
   for(int i=5;i<code.Length;i++){
    int val=code[i]-First;
    if(val<0||val>Mask)return "";
    v=(v<<14)|val;bits+=14;
    while(bits>=6&&n>0){bits-=6;result.Append(Alphabet[(v>>bits)&63]);n--;}
    v&=(1<<bits)-1;
   }
   string raw=result.ToString();
   return n==0&&v==0&&Short(raw)==code?raw:"";
  }
 }
}
