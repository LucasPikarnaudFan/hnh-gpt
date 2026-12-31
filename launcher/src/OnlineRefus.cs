// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh {
    // Ce que dit hnh-online arrive en francais. En anglais : un refus se traduit par son code, une phrase sur un mod par ses mots.
    // Un code neuf, une phrase inconnue : le texte recu, tel quel.
    static class OnlineRefus {
        // {0}, {1} : les noms entre « guillemets » du texte recu, dans leur ordre.
        static readonly Dictionary<string,string> Codes=new Dictionary<string,string>(StringComparer.Ordinal){
            // La demande, le dossier
            {"usage","HNH Online did not understand the request."},
            {"commande.inconnue","This version of HNH Online does not know this command."},
            {"demande.fausse","The request is not written correctly."},
            {"demande.longue","The request is too long."},
            {"interne","HNH Online could not write its answer."},
            {"racine.etrangere","The HNH Online folder already contains something else: nothing is written there."},
            {"racine.fausse","HNH Online needs the full path of its folder."},
            {"dossier.inconnu","The HNH Online folder cannot be found, or is not ours: nothing is written there."},
            {"disque","The drive of this PC refused: nothing was changed. Check its free space, then try again."},
            {"liste.pleine","This list is full."},
            // Toi, ton apparence, tes amis
            {"nom.absent","Choose your name in “Character” first."},
            {"nom.faux","This name does not work: 1 to 24 visible letters."},
            {"texte.faux","This text does not work: visible letters only, on one line, and not too long."},
            {"ami.moi","That is your own ID."},
            {"avatar.faux","This look is not written correctly."},
            {"avatar.inconnu","This look is not available."},
            {"catalogue.faux","The list of looks is damaged."},
            {"identite.abimee","This PC’s identity can no longer be read: the file is damaged, or was copied from another PC or Windows account."},
            {"identite.disque","This PC’s identity could not be saved: check the free space on the drive."},
            {"identite.fausse","This ID is not written correctly."},
            {"identite.windows","Windows could not protect this PC’s identity."},
            // La liaison
            {"reprise.absente","There is no session left to resume."},
            {"invitation.ami","Choose a friend who is not blocked."},
            {"invitation.demande","This invitation request is not written correctly."},
            {"ordre.absent","No session was asked for: open it from the launcher."},
            {"ordre.accord","Playing outside this PC needs your agreement in the launcher."},
            {"ordre.faux","The launcher’s order cannot be read."},
            {"ordre.vieux","This order is more than ten minutes old: start again from the launcher."},
            {"code.faux","This code is incomplete or mistyped. Copy it again in full."},
            {"code.inconnu","The host does not recognize this code. Ask them for today’s code."},
            {"chemin.autre","This code asks for another connection path. Choose it here if you agree."},
            {"chemin.interdit","This PC is set to stay local. Nothing left it."},
            {"hote.absent","The host cannot be found. Check that their session is open."},
            {"hote.ferme","The host closed the connection."},
            {"hote.moi","That is your own session."},
            {"hote.muet","The host did not answer. Try again when they are at their screen."},
            {"hote.perdu","The host stopped answering. Try again."},
            {"hote.parti","The host just left."},
            {"hote.change","The host of this session has changed: ask them for their new code."},
            {"hote.faux","The host sends a list of players that cannot be read."},
            {"amis.seulement","This session is for the host’s friends only. Ask them to add you to their friends."},
            {"entree.refusee","The host said no. Try again later."},
            {"entree.sans_reponse","The host did not answer. Try again later."},
            {"session.finie","The session is over."},
            {"porte.fermee","The host does not let you into this session."},
            {"porte.encombree","Too many people at the door. Try again later."},
            {"partie.pleine","The session is full."},
            {"exclu","The host removed you from this session."},
            {"relais.autre","This code goes through a different relay from the one you accepted."},
            {"relais.faux","The relay address is not written correctly."},
            {"version","You two have different HNH versions. Update both launchers, then try again."},
            {"version.fausse","A version number is not written correctly."},
            {"protocole","You two have different HNH versions. Update both launchers, then try again."},
            {"panne","The network did not open."},
            // Les campagnes
            {"campagne.absente","This campaign is not on this PC."},
            {"campagne.absent","This player is not a member of the campaign."},
            {"campagne.aucune","No campaign is open."},
            {"campagne.autre","This is not the state of this campaign."},
            {"campagne.deja","This player is already in the campaign."},
            {"campagne.demande","The request is not written correctly."},
            {"campagne.dernier","There must be at least one owner: name someone else first."},
            {"campagne.droit","You are not allowed to do this in this campaign."},
            {"campagne.fausse","This campaign is not written correctly."},
            {"campagne.inconnue","This campaign contains something this HNH version does not know. Nothing was changed."},
            {"campagne.mods","This campaign does not have the same mods as this profile: choose the right profile."},
            {"campagne.nom","This name does not work: 1 to 40 visible letters."},
            {"campagne.pleine","This campaign is full."},
            {"campagne.recente","This campaign comes from a newer HNH Online version: update HNH to resume it."},
            {"campagne.vide","The first copy of this campaign has not arrived yet."},
            {"campagne.en_cours","This campaign is being played on this PC: do it in the game, or wait for the session to end."},
            {"campagne.repere","The marker of this campaign cannot be read right now. Try again; if it lasts, choose the continuation to resume."},
            {"campagne.vieux","This state is older than the last checkpoint: it is not saved."},
            {"branche.absente","This continuation is not on this PC."},
            {"coffre.ecriture","The drive refuses to write: it is full or protected."},
            {"coffre.lecture","The campaigns folder cannot be read."},
            {"coffre.marque","This is not the HNH campaigns folder: nothing is written there."},
            {"coffre.melange","The campaigns folder contains something else: nothing is written there while it stays."},
            {"coffre.occupe","Another HNH program is writing to this campaign. Try again in a moment."},
            {"copie.expediteur","This copy does not come from a member of the campaign."},
            {"copie.fausse","The copy of the campaign arrived damaged: it was not kept."},
            {"copie.membre","In this copy, you are not a member of the campaign."},
            {"copie.place","This campaign takes too much space on this PC: this copy was not kept."},
            {"point.abime","This checkpoint is damaged. Choose an earlier one to continue."},
            {"point.absent","This checkpoint is not on this PC."},
            {"etat.numeros","This save carries impossible numbers."},
            {"point.faux","This checkpoint does not match what it says it contains."},
            {"point.impossible","This checkpoint could not be read back: it is not saved. The one before is intact."},
            {"point.numeros","This copy carries impossible numbers: it was not kept."},
            {"point.gros","This campaign is too big."},
            {"point.recent","This checkpoint comes from another HNH Online version: update HNH to read it. Nothing was changed."},
            // Les mods et les profils
            {"exigence.fausse","This session describes its mods wrongly: HNH does not follow it."},
            {"exigences.non","This profile is not ready for this session: see the comparison."},
            {"greffon.accord","“{0}” is a program: HNH cannot check what it does. Turn it on only if you know it."},
            {"mod.abime","“{0}” is damaged or was changed: get the mod from its source and import it again."},
            {"mod.absent","“{0}” is not in your library."},
            {"mod.api","This mod asks for another mod version of HNH: update HNH, or the mod."},
            {"mod.autre_jeu","“{0}” is not made for Script Hook VI, it probably comes from another game: HNH cannot load it."},
            {"mod.chemin","“{0}”: this file name is not allowed in a mod."},
            {"mod.cle","Unknown key “{0}” in the mod."},
            {"mod.couleur","A color is written “#RRGGBB”, for example “#ffcc00”."},
            {"mod.dossier","Choose the mod folder, not a file or a shortcut."},
            {"mod.double","“{0}” is written twice in the mod."},
            {"mod.en_trop","“{0}” is not listed in mod.json. If this is your mod, seal it again."},
            {"mod.faux","The content of the mod cannot be read."},
            {"mod.fiche","The mod.json file is not written correctly: its author has to fix it."},
            {"mod.fichier","“{0}”: HNH does not take this file here."},
            {"mod.format","Unknown format: neither mod.json nor a Script Hook VI plugin (.asi). HNH cannot use it."},
            {"mod.id","The mod’s “id” is written “author.name”: lowercase letters, digits, - and _, 48 characters at most."},
            {"mod.illisible","The content of the mod cannot be read: check the commas, the quotes and the values."},
            {"mod.incomplet","“{0}” is missing from this folder."},
            {"mod.lien","“{0}” is a shortcut to somewhere else: HNH does not follow it."},
            {"mod.lourd","This mod is too big: 256 files, 16 MB per file and 64 MB in all at most."},
            {"mod.manque","“{0}” is missing in the mod."},
            {"mod.nombre","A challenge has 1 to 32 checkpoints and 32 markers at most."},
            {"mod.portee","The mod says it changes nothing for others, but it does: its author has to fix its role."},
            {"mod.position","A position is off the map: x and y up to 20000, z up to 3000."},
            {"mod.programme","“{0}” is a program hidden under another name."},
            {"mod.rayon","The radius of a checkpoint goes from 1 to 50."},
            {"mod.recompense","The reward is too high, or below 1."},
            {"mod.role","The roles of the challenge are not written correctly."},
            {"mod.taille","A size goes from 0.5 to 3."},
            {"mod.texte","A text of the mod is empty, too long, or on several lines."},
            {"mod.valeur","“{0}” does not exist among the allowed values."},
            {"mod.vide","This mod does nothing: its author has to add “local” or “defi”."},
            {"mods.coupes","Your mods are off during this online session. In “More settings”, choose the “No mods” profile: your own profile does not change."},
            {"mods.partie","Your game and this session do not go together. Ask your friend to create a new one."},
            {"mods.occupe","Another mod operation is running: try again in a moment."},
            {"profil.abime","The folder of this profile is damaged or was changed: activate it again."},
            {"profil.absent","The profile “{0}” does not exist."},
            {"profil.actif","This profile is active: activate the one without mods, or another one, first."},
            {"profil.conflit","This profile has a conflict: press “Check” to see it."},
            {"profil.fixe","The profile without mods never changes: create another one."},
            {"profil.hors_ligne","This profile cannot go online: press “Check” to see why."},
            {"profil.plein","This profile already has 64 mods."},
            {"profil.pris","There is already a profile “{0}”."},
            {"profil.texte","This text is not an HNH profile, or it is damaged."},
            {"profil.trop","There are too many profiles: delete one."},
            {"reglage.hors_bornes","“{0}”: this value does not work for “{1}”."},
            {"reglage.inconnu","“{0}” has no setting “{1}”."},
        };
        static readonly Regex Cites=new Regex(@"«\s*(.+?)\s*»",RegexOptions.CultureInvariant);
        static readonly Regex Place=new Regex(@"\{([0-3])\}",RegexOptions.CultureInvariant);

        // Le refus « code », dont le texte recu est « recu », dans la langue du launcher.
        internal static string Texte(string code,string recu){
            string en;
            // (Ce refus se dit sans parler de mods : décision du joueur. Le suivant nommait un bouton que le launcher n'a plus.)
            if(code=="mods.partie"&&!Langue.Anglais)return "Ton jeu et cette partie ne vont pas ensemble. Demande à ton ami d’en créer une nouvelle.";
            if(code=="mods.coupes"&&!Langue.Anglais)return "Tes mods sont coupés pendant cette partie en ligne. Dans « Plus de réglages », prends le profil « Sans mods » : ton profil à toi ne change pas.";
            if((code=="version"||code=="protocole")&&!Langue.Anglais)return "Vos deux HNH n’ont pas la même version. Mettez vos deux launchers à jour, puis réessayez.";
            if(!Langue.Anglais||code==null||!Codes.TryGetValue(code,out en))return recu;
            var noms=Cites.Matches(recu??"");
            bool manque=false;
            string dit=Place.Replace(en,m=>{int i=m.Groups[1].Value[0]-'0';if(i<noms.Count)return noms[i].Groups[1].Value;manque=true;return "";});
            return manque?recu:dit;
        }

        // Les phrases sur les mods et les points de reprise, l'une apres l'autre : (francais, anglais).
        static readonly Tuple<Regex,string>[] Phrases=new[]{
            // Une ligne de comparaison
            P(@"(.+?) (\d\S*) requis, pas actif dans ce profil\.","$1 $2 needed, not on in this profile."),
            P(@"(.+?) (\d\S*) requis, pas sur ce PC\.","$1 $2 needed, not on this PC."),
            P(@"(.+?) (\d\S*) requis, (\d\S*) installé\.","$1 $2 needed, $3 installed."),
            P(@"(.+?) (\d\S*) : même numéro que le tien, mais pas les mêmes fichiers\.","$1 $2: same number as yours, but not the same files."),
            P(@"« Préparer » fera une copie de ton profil avec la version (\S+)\.","“Prepare my profile” will make a copy of your profile with version $1."),
            P(@"Prends la version (\S+) \((?:.+?)\) depuis sa source, puis « Importer un mod » : HNH ne la télécharge pas\.","Get version $1 from its source, then “Import a mod”: HNH does not download it."),
            P(@"Facultatif : sans lui, tu verras une apparence plus simple\.","Optional: without it, you will see a simpler look."),
            P(@"Sans lui, tu peux jouer, mais pas prendre la suite de l'hôte\.","Without it, you can play, but not take over from the host."),
            P(@"« Préparer » le réglera comme chez l'hôte, dans une copie de ton profil\.","“Prepare my profile” will set it like the host’s, in a copy of your profile."),
            P(@"C'est un programme : une partie n'a pas le droit d'en demander un\.","It is a program: a session is not allowed to ask for one."),
            P(@"La partie lui demande des réglages qu'il n'a pas : c'est à l'hôte de corriger son profil\.","The session asks for settings it does not have: the host has to fix their profile."),
            P(@"« (.+?) » en a besoin, mais il se charge trop tard : c'est à l'hôte de corriger son profil\.","“$1” needs it, but it loads too late: the host has to fix their profile."),
            P(@"« (.+?) » en a besoin, mais il n'est pas dans cette partie, ou trop vieux : c'est à l'hôte de corriger son profil\.","“$1” needs it, but it is not in this session, or it is too old: the host has to fix their profile."),
            P(@"Il faut la même version du jeu chez tous\.","Everyone needs the same game version."),
            P(@"Vos deux HNH n'ont pas la même version : mettez vos deux launchers à jour\.","You two have different HNH versions: update both launchers."),
            P(@"Vos versions de HNH Online ne se parlent pas : celui qui a la plus ancienne met HNH à jour\.","Your HNH Online versions cannot talk to each other: whoever has the older one updates HNH."),
            P(@"Cette partie utilise une autre API de mods : mets HNH à jour\.","This session uses another mod API: update HNH."),
            P(@"Coupé dans le profil préparé : il ne va pas avec les mods de cette partie\.","Turned off in the prepared profile: it does not go with this session’s mods."),
            P(@"Cette partie se joue sans lui : « Préparer » fera une copie de ton profil où il n'est pas\.","This session is played without it: “Prepare my profile” will make a copy of your profile without it."),
            P(@"Pas le même ordre de chargement : « Préparer » prendra celui de l'hôte\.","Not the same loading order: “Prepare my profile” will take the host’s."),
            P(@"C'est à l'hôte de corriger son profil\.","The host has to fix their profile."),
            P(@"Seulement dans « (.+?) »\.","Only in “$1”."),
            P(@"Actif seulement dans « (.+?) »\.","On only in “$1”."),
            P(@"Même numéro, fichiers différents\.","Same number, different files."),
            P(@"Pas les mêmes réglages\.","Not the same settings."),
            P(@"L'ordre de chargement n'est pas le même\.","The loading order is not the same."),
            // Un constat sur un profil
            P(@"« (.+?) » (\S+) n'est pas dans ta bibliothèque, ou il y est abîmé\.","“$1” $2 is not in your library, or it is damaged there."),
            P(@"Importe-le de nouveau depuis sa source, ou désactive-le dans ce profil\.","Import it again from its source, or turn it off in this profile."),
            P(@"Ces mods s'attendent les uns les autres : ((?:\S+ → )+\S+)\.","These mods wait for each other: $1."),
            P(@"Désactives-en un, et signale-le à son auteur\.","Turn one of them off, and tell its author."),
            P(@"« (.+?) » est un programme : HNH ne peut pas vérifier ce qu'il fait\.","“$1” is a program: HNH cannot check what it does."),
            P(@"Ne l'active que si tu sais d'où il vient, et confirme-le\.","Turn it on only if you know where it comes from, and confirm it."),
            P(@"« (.+?) » ne marche qu'en solo : personne ne peut vérifier ce qu'il change\.","“$1” only works solo: nobody can check what it changes."),
            P(@"Pour jouer en ligne, fais une copie du profil sans lui\.","To play online, make a copy of the profile without it."),
            P(@"« (.+?) », réglage « (.+?) » : il faut .+?\.(?= Remets| C'est|\z)","“$1”: this value does not work for “$2”."),
            P(@"« (.+?) » n'a pas de réglage « (.+?) »\.","“$1” has no setting “$2”."),
            P(@"Remets ce réglage à sa valeur d'origine\.","Put this setting back to its original value."),
            P(@"« (.+?) » a besoin de « (.+?) », qui n'est pas actif\.","“$1” needs “$2”, which is not on."),
            P(@"Active « (.+?) » dans ce profil\.","Turn on “$1” in this profile."),
            P(@"Importe « (.+?) » (\S+) ou plus récent depuis sa source, puis active-le\.","Import “$1” $2 or newer from its source, then turn it on."),
            P(@"« (.+?) » a besoin de « (.+?) » (\S+) ou plus récent ; tu as le (\S+)\.","“$1” needs “$2” $3 or newer; you have $4."),
            P(@"Importe « (.+?) » (\S+) ou plus récent depuis sa source, et prends-le dans ce profil\.","Import “$1” $2 or newer from its source, and use it in this profile."),
            P(@"« (.+?) » doit se charger avant « (.+?) »\.","“$1” must load before “$2”."),
            P(@"Monte « (.+?) » au-dessus de « (.+?) »\.","Move “$1” above “$2”."),
            P(@"« (.+?) » change la partie, mais il dépend de « (.+?) », qui est personnel : les autres ne sauraient pas qu'il le leur faut\.","“$1” changes the session, but it depends on “$2”, which is personal: the others would not know they need it."),
            P(@"C'est à son auteur de le corriger\. En ligne, joue sans lui\.","Its author has to fix it. Online, play without it."),
            P(@"« (.+?) » et « (.+?) » ne vont pas ensemble : leur auteur le dit\.","“$1” and “$2” do not go together: their author says so."),
            P(@"« (.+?) » et « (.+?) » veulent tous les deux changer « (.+?) »\.","“$1” and “$2” both want to change “$3”."),
            P(@"« (.+?) » et « (.+?) » apportent le même fichier : « (.+?) »\.","“$1” and “$2” bring the same file: “$3”."),
            P(@"Désactive l'un des deux\.","Turn one of the two off."),
            // Le motif d'un point de reprise
            P(@"Restauré :","Restored:"),
            P(@"Nouvelle campagne\z","New campaign"),
            P(@"Campagne modifiée\z","Campaign changed"),
            P(@"Début de partie\z","Session started"),
            P(@"Fin de partie\z","Session ended"),
            P(@"Sauvegarde\z","Saved"),
            P(@"Membres modifiés\z","Members changed"),
            P(@"Réglages modifiés\z","Settings changed"),
            P(@"mission réussie\z","Mission completed"),
            P(@"point de reprise\z","Checkpoint"),
            P(@"Défi réussi : (.+)\z","Challenge completed: $1"),
            P(@"Passage de relais\z","Host handover"),
            P(@"Version de l'ancien hôte\z","The former host’s version"),
            P(@"Hôte perdu\z","Host lost"),
            P(@"Reprise à part\z","Continued apart"),
            P(@"Changement d'hôte\z","Host changed"),
            // Pourquoi une suite est gardee a part, et une campagne a reparer
            P(@"([^«»]{1,24}) n'est plus membre\z","$1 is no longer a member"),
            P(@"([^«»]{1,24}) devient propriétaire\z","$1 becomes owner"),
            P(@"([^«»]{1,24}) devient gérant\z","$1 becomes manager"),
            P(@"([^«»]{1,24}) devient membre\z","$1 becomes a member"),
            P(@"([^«»]{1,24}) devient invité\z","$1 becomes a guest"),
            P(@"([^«»]{1,24}) devient inconnu\z","$1 loses their role"),
            P(@"([^«»]{1,24}) est invité comme propriétaire\z","$1 is invited as owner"),
            P(@"([^«»]{1,24}) est invité comme gérant\z","$1 is invited as manager"),
            P(@"([^«»]{1,24}) est invité comme membre\z","$1 is invited as a member"),
            P(@"([^«»]{1,24}) est invité comme invité\z","$1 is invited as a guest"),
            P(@"à vérifier\z","to be checked"),
            P(@"Campagne à réparer\z","Campaign to repair"),
            // Les noms de ce qui n'est pas un mod, et les valeurs
            P(@"Le jeu\z","The game"),
            P(@"L'API des mods\z","The mod API"),
            P(@"Joueur bloqué\z","Blocked player"),
            P(@"Sans mods\z","No mods"),
            P(@"En ligne : ","Online: "),
            P(@"mes mods personnels\z","my personal mods"),
            P(@"Profil importé( \d+)?\z","Imported profile$1"),
            P(@"(\S+) ou plus\z","$1 or newer"),
            P(@"(.+) : oui\z","$1: yes"),
            P(@"(.+) : non\z","$1: no"),
            P(@"(.+) : rien\z","$1: nothing"),
        };
        // (L'apostrophe, droite ou courbe, est la meme.)
        static Tuple<Regex,string> P(string fr,string en){return Tuple.Create(new Regex(@"\G"+fr.Replace("'","['’]"),RegexOptions.CultureInvariant),en);}

        // Tout est connu, ou rien n'est traduit : jamais une phrase moitie francaise, moitie anglaise.
        internal static string Phrase(string recu){
            if(!Langue.Anglais||String.IsNullOrEmpty(recu)||recu.Length>2000)return recu;
            var dit=new StringBuilder();
            for(int i=0;i<recu.Length;){
                if(recu[i]==' '){dit.Append(' ');i++;continue;}
                var trouve=Phrases.Select(p=>new{M=p.Item1.Match(recu,i),En=p.Item2}).FirstOrDefault(x=>x.M.Success&&x.M.Length>0);
                if(trouve==null)return recu;
                dit.Append(trouve.M.Result(trouve.En));
                i=trouve.M.Index+trouve.M.Length;
            }
            return dit.ToString();
        }
        // « Fin de partie (gardé à part) » : le motif, puis le mot, chacun dans la langue du launcher.
        internal static string Motif(string recu){
            const string part=" (gardé à part)";
            return recu.EndsWith(part,StringComparison.Ordinal)?Phrase(recu.Substring(0,recu.Length-part.Length))+Langue.L(" (gardé à part)"," (kept apart)"):Phrase(recu);
        }
        // « Sam devient gérant, Lou n'est plus membre » : toutes, ou aucune.
        internal static string Raisons(string recu){
            var l=recu.Split(new[]{", "},StringSplitOptions.None);
            var dites=l.Select(x=>x=="…"?x:Phrase(x)).ToArray();
            return Langue.Anglais&&l.Where((x,i)=>x!="…"&&dites[i]==x).Any()?recu:String.Join(", ",dites);
        }
    }
}
