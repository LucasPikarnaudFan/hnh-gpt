// SPDX-License-Identifier: GPL-3.0-or-later
// Private WPF child. No command-line tickets, logs, remote inputs or game control.
'use strict';
const fs=require('node:fs'),path=require('node:path');
const {isIPv4}=require('node:net');
const {createInterface}=require('node:readline');
const errors={
  usage:'Choisis un rôle et un mode de jeu dans le launcher.',
  saisie:'Demande du launcher illisible. Rouvre le salon.',
  mode:'Le mode demandé diffère du code. Relis le code et vérifie le mode avant de rejoindre.',
  liaison:'Vérifie le choix Internet ou réseau privé. Il doit correspondre au code de ton ami.',
  internet_absent:'Le module Internet est absent ou incompatible. Vérifie le paquet Online.',
  internet:'La liaison Internet est indisponible. Vérifie les deux connexions et recrée le salon.',
  invitation:'Code invalide ou expiré. Demande à ton ami de créer un nouveau salon.',
  endpoint:'Choisis une adresse IPv4 de ton réseau privé ou de ton VPN privé.',
  remote_disabled:'Cette adresse ne correspond pas à une liaison privée autorisée.',
  listen:'Écoute indisponible. Vérifie la carte réseau choisie et ferme les autres salons.',
  connect:'Hôte injoignable. Vérifie la connexion et demande un code actif.',
  admission:'Aucun partenaire admis à temps. Vérifie la connexion et recrée le salon.',
  refused:'L’hôte a refusé la demande ou fermé le salon.',
  closed:'Le salon est fermé. Demande un nouveau code à l’hôte.',
  partenaire:'Partenaire déconnecté avant le lancement. Le jeu reste fermé.',
  garde:'Vérification de la présence du partenaire interrompue. Relais fermé.',
  relais:'Le relais local n’est plus disponible. Vérifie les modules Online.',
  identity:'La création de la session privée a échoué. Vérifie la date et l’heure de Windows.',
  compilation:'Les modules Online ne correspondent pas à leur inventaire. Vérifie le paquet Duo.',
  moteur:'Le contrôle de la RC3 Duo a échoué. Vérifie la coop, les droits du dossier et la compatibilité du processeur x86-64-v3.',
  paquet:'Le moteur HNH Duo RC3 est incomplet ou modifié. Vérifie son installation.',
  serie:'Choisis Series X ou Series S sur ce poste.',
  version:'La coop exige la version Xbox Series 1.0.2.1 du jeu en x64.',
  chemin:'Un dossier ou un fichier de l’installation est absent ou incompatible.',
  profil:'Le profil de test doit être neuf, isolé et accessible en écriture.',
  copie:'Les fichiers du profil neuf n’ont pas passé la vérification.',
  module:'Le profil de test contient un module inattendu.',
  jeu:'Le dossier du jeu est introuvable. Vérifie le profil Series choisi sur ce poste.',
  occupe:'Une autre partie est active. Ferme-la normalement avant de réessayer.',
  hote:'Le moteur de test ne s’est pas terminé normalement. Vérifie les prérequis locaux.',
  simulation:'Aucun mouvement réciproque confirmé. Recommence le diagnostic avec ton ami.',
  delai:'Délai du diagnostic dépassé. Vérifie la connexion.',
  aucune:'Aucune position locale transmise. Vérifie le module et le passage à pied.',
  isole:'Aucune position distante préparée. Rapprochez-vous en jeu libre.',
  blocage:'Retrait du personnage non confirmé. L’emplacement a été bloqué par précaution.',
  bilan:'Écriture du bilan impossible. Vérifie les droits et l’espace disponible.',
  EACCES:'Lecture ou écriture refusée. Vérifie les droits sur le dossier Online.',
  EPERM:'Accès aux fichiers Online refusé. Vérifie les droits sur le dossier.',
  ENOSPC:'Espace insuffisant pour créer un profil isolé.'
};
function message(e){
  const k=e?.message;
  if(Object.hasOwn(errors,k))return errors[k];
  if(Object.hasOwn(errors,e?.code))return errors[e.code];
  if(e?.code==='ENOENT'||e?.code==='ENOTDIR'){
    const name=path.basename(String(e.path||'')).toLowerCase();
    if(['game-dir.txt','game_scarlett_master.exe'].includes(name))return errors.jeu;
    if(/[/\\]Moteur-HNH(?:[/\\]|$)/i.test(e.path||''))return errors.paquet;
    return 'Fichier requis absent. Vérifie le paquet Online, la coop locale et le dossier du profil choisi.';
  }
  return 'Vérification incomplète. Contrôle les modules Online, la coop locale et le dossier du profil choisi.';
}
function address(host){
  if(typeof host!=='string'||!isIPv4(host))throw Error('endpoint');
  const [a,b]=host.split('.').map(Number);
  if(host==='127.0.0.1')return false;
  if(a===10||a===192&&b===168||a===172&&b>=16&&b<=31||a===100&&b>=64&&b<=127)return true;
  throw Error('endpoint');
}
function counts(obj,fields){
  const safe={};
  for(const name of fields.split(' ')){
    const x=obj?.[name];
    if(typeof x==='boolean'||Number.isSafeInteger(x)&&x>=0)safe[name]=x;
  }
  return safe;
}
// Do not serialize error strings, paths, input, identities or entire reports.
function filtered(pair){
  const x=pair.report();
  return {...counts(x,'openings losses tx rx written removed discarded writeErrors fatal vehicle combat combatActive mission passenger story enemy damage invalidWorld'),
    transport:counts(x.transport,'admissions denied disconnects timeouts accepted sent rejected localRejected coalesced expired partialBytes stale')};
}
function preview(raw){
  if(typeof raw!=='string'||raw.length>1800)throw Error('invitation');
  const code=raw.trim();
  if(code.startsWith('HNH10.'))return {code,...require('./transport/internet.cjs').previewInternet(code)};
  if(!/^HNH9\.[A-Za-z0-9._-]{1,1495}$/.test(code))throw Error('invitation');
  const p=require('./transport/duo.cjs').previewSalon(code);
  if(!['partie','diagnostic'].includes(p.mode))throw Error('mode');
  return {code,mode:p.mode,internet:false,allowRemote:address(p.host)};
}
async function run(){
  let closing=false,ending=false,shutdown,confirm,reason,failedOutput=false,gameStarted=false;
  const abort=new Promise((_,reject)=>{shutdown=reject;});
  abort.catch(()=>{});
  function stop(err=Error('annuler')){
    if(ending||closing)return;
    reason=err;closing=true;confirm?.(false);confirm=null;shutdown(err);
  }
  const lost=()=>{failedOutput=true;stop();};
  process.stdout.on('error',lost);process.stdout.once('close',lost);
  process.stdin.on('error',()=>stop());
  process.once('SIGINT',()=>stop());process.once('SIGTERM',()=>stop());
  function send(event,fields={}){
    if(failedOutput||process.stdout.destroyed)return;
    process.stdout.write(JSON.stringify({event,...fields})+'\n');
  }
  const status=text=>{if(!closing)send('status',{text});};
  let first,received=false,action,mode;
  const request=new Promise(resolve=>{first=resolve;});
  const input=createInterface({input:process.stdin,crlfDelay:Infinity,terminal:false,historySize:0});
  input.on('line',line=>{
    if(closing||ending)return;
    try{
      if(line.length>4096)throw Error();
      const cmd=JSON.parse(line.replace(/^\uFEFF/,''));
      if(!cmd||Array.isArray(cmd)||typeof cmd.action!=='string')throw Error();
      if(cmd.action==='annuler'){stop();return;}
      if(!received){received=true;action=cmd.action;first(cmd);return;}
      if(cmd.action!=='accepter'||!confirm)throw Error();
      const accept=confirm;confirm=null;accept(true);
    }catch{stop(Error('saisie'));}
  });
  input.on('error',()=>stop());
  input.once('close',()=>{if(action!=='apercu'&&action!=='controle')stop();});
  const wait=async promise=>Promise.race([abort,promise]);
  let ctx,pair,watcher,guardProc,local,bridge,sim,retry,dead,meter,report,summary='',previewOnly=false,admitted=false;
  const alive=()=>!closing&&!pair?.stop&&!guardProc?.status().failed;
  function active(){
    if(!alive())throw reason||Error('relais');
  }
  function checkPin(pin){
    if(typeof pin!=='string'||!/^\d{6}$/.test(pin))throw Error('admission');
  }
  function confirmPin(pin){
    checkPin(pin);
    if(!alive()||confirm)return Promise.resolve(false);
    return new Promise(resolve=>{
      confirm=resolve;
      send('confirmation',{text:'Compare le numéro '+pin+' avec ton ami de vive voix. Accepte uniquement si vos deux numéros sont identiques.'});
    });
  }
  try{
    const cmd=await wait(request);
    active();
    // A console is chosen by this PC. Never derive it from a remote invitation.
    const serie=cmd.serie===undefined?'X':cmd.serie;
    if(serie!=='X'&&serie!=='S')throw Error('serie');
    const internet=cmd.internet===undefined?false:cmd.internet;
    if(typeof internet!=='boolean')throw Error('liaison');
    if(action==='apercu'){
      const p=preview(cmd.code);
      previewOnly=true;
      send('apercu',{mode:p.mode,internet:p.internet});
    }else if(action==='controle'){
      status('Vérification des fichiers Online, de la coop locale et du profil Series '+serie+'…');
      const data=await wait(require('./hote-local.cjs').inspect(serie));
      summary='RC3 Duo vérifiée. '+data.known.size+' fichiers de la coop et '+Object.keys(data.verified).length+' modules vérifiés. Aucun lancement.';
    }else{
      const guest=action==='invite',witnessMode=action==='temoin';
      if(!['hote','invite','temoin'].includes(action))throw Error('usage');
      mode=cmd.mode;
      if(witnessMode?mode!=='temoin':!['partie','diagnostic'].includes(mode))throw Error('mode');
      const game=mode!=='diagnostic',slot=Number(guest);
      const ticket=guest?preview(cmd.code):null;
      if(guest&&ticket.mode!==mode)throw Error('mode');
      if((internet&&(witnessMode||Object.hasOwn(cmd,'host')))||(guest&&ticket.internet!==internet))throw Error('liaison');
      const remote=!internet&&(guest?ticket.allowRemote:!witnessMode&&address(cmd.host));
      const {Pair}=require('./liaison.cjs');
      const {guard,witness,simulator}=require('./presence.cjs');
      const {fresh}=require('./snapshots.cjs');
      status('Vérification des modules Online…');
      await wait(require('./controle.cjs').verify(game));
      active();
      ctx={...fresh(slot,path.join(__dirname,'sessions')),mode,serie};
      report={protocole:'C22-07',moteur:'HNH-RC3-Duo-07',started:new Date().toISOString(),role:guest?'invite':'hote',mode,internet,simulation:!game,video:false};
      if(game)report.serieDemandee=serie;
      const {prepareIdentity}=require('./transport/duo.cjs');
      prepareIdentity(slot,cmd.ephemeral);
      if(witnessMode)prepareIdentity(1,cmd.partner);
      delete cmd.ephemeral;delete cmd.partner;
      pair=new Pair(ctx);
      const d=pair.transport;
      await wait(pair.start());active();
      guardProc=guard(pair);
      watcher=setInterval(()=>{if(!alive())stop(Error(guardProc.status().failed?'garde':'relais'));},250);
      const reconnect=()=>{
        if(!alive()||d.connected)return;
        retry=setTimeout(async()=>{
          if(!alive()||d.connected)return;
          try{await d.rejoinSalon();}catch{if(alive())reconnect();}
        },2500);
      };
      d.on('up',()=>{
        if(!alive())return;
        clearTimeout(retry);
        send('connected');
        if(admitted)status('Partenaire reconnecté. Reprise des échanges Duo.');
      });
      d.on('down',()=>{
        if(closing||!admitted)return;
        if(!gameStarted&&game){stop(Error('partenaire'));return;}
        if(witnessMode){stop(Error('relais'));return;}
        status('Liaison interrompue. Retrait du partenaire et attente de reconnexion.');
        if(guest){clearTimeout(retry);reconnect();}
      });
      if(internet){
        status('Préparation de la liaison Internet entre les deux postes…');
        const {Internet}=require('./transport/internet.cjs');
        bridge=new Internet(stop);
        if(guest){
          await wait(bridge.join(d,ticket.code,{internet,mode,onPin:pin=>{
            checkPin(pin);status('Numéro à comparer avec l’hôte de vive voix, '+pin+'. Attends son accord.');
          }}));
        }else{
          await wait(bridge.host(d,{internet,confirm:confirmPin,onCode:(code,expires)=>{
            if(closing)return;
            const seconds=Math.max(0,Math.floor((expires-Date.now())/1000));
            send('invitation',{code});status('Transmets le code Internet en privé à ton ami. Validité restante à la création du code affiché, '+seconds+' s.');
          }}));
        }
      }else if(witnessMode){
        status('Préparation du témoin local sur un profil neuf…');
        const setup=witness(pair).then(w=>{if(closing)w.close();else local=w;});
        await wait(setup);
      }else if(guest){
        status('Connexion au salon privé…');
        await wait(d.joinSalon(ticket.code,{allowRemote:remote,onPin:pin=>{
          checkPin(pin);status('Numéro à comparer avec l’hôte de vive voix : '+pin+'. Attends son accord.');
        }}));
      }else{
        await wait(d.hostSalon({host:cmd.host,port:remote?42622:0,allowRemote:remote,confirm:confirmPin,onCode:code=>{
          if(closing)return;
          send('invitation',{code});status('Transmets le code en privé à ton ami. Il est valable deux minutes.');
        }}));
      }
      active();
      if(!d.connected||!pair.link)throw Error('partenaire');
      admitted=true;
      meter=setInterval(()=>{
        if(alive()&&d.connected){
          const c=pair.stats;
          status('Mouvements envoyés '+c.tx+' · reçus '+c.rx+' · préparés '+c.written+' · retraits '+c.removed);
        }
      },5000);
      if(!game){
        status('Diagnostic en cours pendant 8 secondes. Les mouvements sont simulés.');
        dead=setTimeout(()=>stop(Error('delai')),18000);
        sim=simulator(ctx,8000);
        const info=await wait(sim.result);
        active();
        report.cpp=counts(info,'slot samples fresh arrivals retired');
        if(!pair.stats.tx||!pair.stats.rx||!pair.stats.written)throw Error('simulation');
        summary='Diagnostic réussi. Mouvements simulés envoyés et reçus sur ce poste. Vérifie le résultat chez ton ami.';
      }else{
        status('Profil Series '+serie+' neuf et séparé. Contrôle des fichiers avant lancement…');
        await wait(require('./hote-local.cjs').start(ctx,()=>{
          // Synchronous last check immediately before the existing host spawns.
          if(!alive()||gameStarted||!d.connected||!pair.link||process.stdout.destroyed)return false;
          gameStarted=true;send('jeu');return true;
        }));
        active();
        if(!gameStarted)throw Error('hote');
        if(!pair.stats.tx)throw Error('aucune');
        if(!pair.stats.written)throw Error('isole');
        summary='Partie terminée. Les deux positions ont été échangées sur ce poste.';
      }
    }
  }catch(e){reason??=e;}
  finally{
    ending=true;closing=true;
    clearTimeout(dead);clearTimeout(retry);clearInterval(watcher);clearInterval(meter);
    confirm?.(false);confirm=null;
    input.close();process.stdin.pause();
    // Close only our transport, guard and diagnostic helpers. SessionDuo owns
    // the real engine until normal game exit, even if WPF disappears first.
    local?.close();sim?.stop();pair?.close();
    if(bridge)await bridge.close();
    if(guardProc){
      await guardProc.close();
      if(guardProc.status().failed)reason??=Error('garde');
    }
    if(ctx&&report){
      if(pair)report.relais=filtered(pair);
      if(guardProc)report.presence=counts(guardProc.status(),'sent accepted failed');
      if(local)report.temoin=counts(local.stats,'cycles hide states');
      if(gameStarted){
        const m=await require('./analyse.cjs').inspectLog(ctx.dir);
        report.module=counts(m,'indisponible relais_absent module_actif creation_demandee premiere_pose_appliquee retrait_demande retrait_confirme blocage offre_voiture deux_sieges sortie_voiture voiture_desactivee combat_actif indicateur_combat defi_aller defi_retour defi_reussi defi_arrete histoire_proposee histoire_accord_manuel histoire_desaccord histoire_suspendue histoire_indisponible cible_confirmee cible_indisponible tir_observe degats_relus degats_confirmes degats_suspendus degats_indisponibles degats_incertains degats_hud_absent');
        if(m?.degats_incertains||m?.degats_relus>m?.degats_confirmes){
          report.verificationPV=true;
          summary+=' Impact sans confirmation des deux PC. Abandonnez la cible et comparez vos bilans.';
        }
        if(!reason&&m?.blocage)reason=Error('blocage');
        else if(!m?.premiere_pose_appliquee)summary+=' Application à l’écran non confirmée.';
      }
      report.lancementDemande=gameStarted;
      report.fin=new Date().toISOString();report.resultat=!reason?'terminé':reason.message==='annuler'?'annulé':'interrompu';
      try{fs.writeFileSync(path.join(ctx.dir,'bilan.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});}
      catch{reason??=Error('bilan');}
    }
  }
  const cancelled=reason?.message==='annuler';
  if(reason&&!cancelled)send('erreur',{text:message(reason)});
  if(!previewOnly)send('fin',{ok:!reason,text:cancelled?
    (gameStarted?'Relais arrêté. Ferme le jeu normalement.':'Salon annulé.'):reason?message(reason):summary});
  return reason?1:0;
}
if(require.main===module){
  let exiting=false;
  function finish(code){
    if(exiting)return;
    exiting=true;
    // Flush terminal JSON, even when a previously started engine still owns
    // a child handle. We never kill that process or call a process-tree API.
    if(process.stdout.destroyed)process.exit(code);
    setTimeout(()=>process.exit(code),1200).unref();
    process.stdout.write('',()=>process.exit(code));
  }
  function panic(){
    if(exiting)return;
    if(!process.stdout.destroyed)process.stdout.write('{"event":"erreur","text":"Arrêt imprévu du relais local."}\n{"event":"fin","ok":false,"text":"Relais arrêté."}\n');
    finish(1);
  }
  process.once('uncaughtException',panic);
  process.once('unhandledRejection',panic);
  run().then(finish,panic);
}
