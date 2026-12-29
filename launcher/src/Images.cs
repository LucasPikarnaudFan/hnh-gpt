// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Windows.Media.Imaging;

namespace Hnh {
    // Les images rangées dans le launcher (dossier images\ de l’atelier). Une image absente ou abîmée : rien, et le launcher se dessine sans elle.
    static class Images {
        static readonly Dictionary<string,BitmapSource> lues=new Dictionary<string,BitmapSource>(StringComparer.Ordinal);
        internal static bool Existe(string nom){return Assembly.GetExecutingAssembly().GetManifestResourceInfo("image."+nom)!=null;}
        // « largeur » : la largeur voulue en points d’écran ; l’image est réduite en la lisant, elle prend moins de mémoire. 0 : telle quelle.
        internal static BitmapSource Lire(string nom,int largeur=0,bool garder=false){
            string cle=nom+"|"+largeur;
            BitmapSource b;
            if(lues.TryGetValue(cle,out b))return b;
            try{
                using(var s=Assembly.GetExecutingAssembly().GetManifestResourceStream("image."+nom)){
                    if(s==null)return null;
                    var i=new BitmapImage();
                    i.BeginInit();
                    i.CacheOption=BitmapCacheOption.OnLoad;
                    i.CreateOptions=BitmapCreateOptions.IgnoreColorProfile;
                    if(largeur>0)i.DecodePixelWidth=largeur;
                    i.StreamSource=s;
                    i.EndInit();
                    i.Freeze();
                    b=i;
                }
            }catch(IOException){return null;}catch(NotSupportedException){return null;}catch(FileFormatException){return null;}catch(ArgumentException){return null;}
            if(garder)lues[cle]=b;
            return b;
        }
        // La même image, minuscule et floue : ce qu’on devine derrière un verre dépoli. Calculée une fois ; agrandie, elle ne coûte rien.
        internal static BitmapSource Floue(string nom){
            var b=Lire(nom,96);
            if(b==null)return null;
            var c=new FormatConvertedBitmap(b,System.Windows.Media.PixelFormats.Bgr32,null,0);
            int l=c.PixelWidth,h=c.PixelHeight;
            var p=new byte[l*h*4];
            c.CopyPixels(p,l*4,0);
            var q=new byte[p.Length];
            for(int tour=0;tour<3;tour++){
                Flouter(p,q,l,h,4,l*4);
                Flouter(q,p,h,l,l*4,4);
            }
            var s=BitmapSource.Create(l,h,96,96,System.Windows.Media.PixelFormats.Bgr32,null,p,l*4);
            s.Freeze();
            return s;
        }
        // Une moyenne sur neuf points, le long des lignes (ou des colonnes).
        static void Flouter(byte[] de,byte[] vers,int n,int m,int pas,int ligne){
            for(int j=0;j<m;j++)for(int i=0;i<n;i++)for(int k=0;k<3;k++){
                int s=0;
                for(int r=-4;r<=4;r++)s+=de[j*ligne+Math.Max(0,Math.Min(n-1,i+r))*pas+k];
                vers[j*ligne+i*pas+k]=(byte)(s/9);
            }
        }
    }
}
