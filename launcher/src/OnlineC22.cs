// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh {
    sealed partial class VuePrincipale {
        internal Button BoutonOnline(bool libre){
            var b=Ui.Bouton("ONLINE  ·  DUO",()=>Agir(OuvrirSalon),null,true);
            b.Foreground=Ui.B("Cyan");
            b.Margin=new Thickness(10,0,0,0);b.ToolTip="HNH Duo C22-05 • Héberger ou rejoindre sur Series X ou S";
            System.Windows.Automation.AutomationProperties.SetName(b,"Online à deux");
            SurvolGpt(b,-2,true);return b;
        }
        internal static DuoWindow FenetreDuo(string dir){
            var setup=new DuoSetup(DuoSetup.DefaultHome);
            return new DuoWindow(dir,DuoFiles.Node,DuoSetup.DefaultHome,
                (game,serie)=>DuoFiles.Check(dir,game,setup.Root(serie),serie),false,C1927.Small);
        }
        Task OuvrirSalon(){
            if(VerrouVersion||!E.Charge){Dire("Attends la fin du chargement ou ferme la partie en cours pour ouvrir Online.","Alerte");return Task.CompletedTask;}
            var owner=Window.GetWindow(this);
            E.Occupe=true;
            try{
                var dlg=FenetreDuo(PaquetDuo.Preparer());
                if(owner!=null){dlg.Owner=owner;dlg.WindowStartupLocation=WindowStartupLocation.CenterOwner;}
                dlg.ShowDialog();
            }catch(Exception e){Dire("Online indisponible. "+e.Message,"Alerte");}
            finally{E.Occupe=false;Rafraichir();}
            return Task.CompletedTask;
        }
    }
}
