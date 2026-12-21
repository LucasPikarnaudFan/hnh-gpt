// SPDX-License-Identifier: GPL-3.0-or-later
'use strict';
const fs=require('node:fs'),path=require('node:path');
const {isIP}=require('node:net');
const {createInterface}=require('node:readline');
const {Pair}=require('./liaison.cjs');
const {fresh}=require('./snapshots.cjs');
const {guard,witness,simulator}=require('./presence.cjs');
const ctrl=require('./controle.cjs');
const engine=require('./hote-local.cjs');
const say=(...x)=>console.log(...x);
function config(raw,port,agree){
  const host=raw||'127.0.0.1';
  const loop=host==='127.0.0.1'||host==='::1';
  if(!loop&&agree!=='RESEAU')throw Error('accord');
  if(!isIP(host)||!Number.isInteger(port)||port<1024||port>65535)throw Error('endpoint');
  return {host,port,allowRemote:!loop};
}
function questions(){
  const rl=createInterface({input:process.stdin,crlfDelay:Infinity,terminal:false,historySize:0});
  const iter=rl[Symbol.asyncIterator]();
  return {ask:async q=>{
    say(q);
    const line=await iter.next();
    if(line.done||line.value.length>2300)throw Error('saisie');
    return line.value.trim();
  },end:()=>{rl.close();process.stdin.pause();}};
}
async function run(args){
  if(args.length===1&&args[0]==='controle'){
    const {known,verified}=await engine.inspect();
    say('Vérification statique réussie.',known.size,'fichiers du mod et',Object.keys(verified).length,'modules locaux. Aucun lancement.');
    return;
  }
  const [role,mode,short]=args;
  if(!['hote','invite'].includes(role)||!['diagnostic','temoin','partie'].includes(mode)||
      mode==='temoin'&&role!=='hote'||args.length>3||short&&!(short==='--court'&&mode==='diagnostic'))throw Error('usage');
  const slot=Number(role==='invite'),game=mode!=='diagnostic';
  if(game&&!process.stdin.isTTY)throw Error('console');
  await ctrl.verify(game);
  const started=new Date().toISOString();
  const ctx={...fresh(slot,path.join(__dirname,'sessions')),mode};
  const pair=new Pair(ctx),d=pair.transport,io=questions();
  let guardProc,local,sim,closing=false,watcher,timeout,retry,resolveEnd,rejectEnd,connecting=false,begin=false;
  const report={started,role,mode,simulation:!game,jeuLance:false,observationsVisuelles:'non verifiees',video:false};
  const end=new Promise((res,rej)=>{resolveEnd=res;rejectEnd=rej;});end.catch(()=>{});
  const close=()=>{closing=true;clearInterval(watcher);clearTimeout(timeout);clearTimeout(retry);local?.close();sim?.stop();pair.close();io.end();};
  const abort=()=>{rejectEnd(Error('interruption'));close();};
  process.once('SIGINT',abort);process.once('SIGTERM',abort);
  try{
    await pair.start();
    guardProc=guard(pair);
    watcher=setInterval(()=>{
      if(pair.stop&&!closing)rejectEnd(Error(guardProc.status().failed?'garde':'relais'));
    },250);
    d.on('up',()=>{say('Liaison établie.');if(!begin&&!game){
      begin=true;sim=simulator(ctx,short?3700:45000);
      sim.result.then(result=>{report.cpp=result;resolveEnd();},rejectEnd);
    }});
    d.on('down',()=>{if(!closing)say('Liaison interrompue. Retrait du partenaire demandé.');});
    if(game){
      say('Essai de développement Series X à pied, profil séparé. Aucune sauvegarde solo importée.');
      if(await io.ask('Ferme le jeu solo. Tape ESSAI pour lancer cet essai séparé.')!=='ESSAI')throw Error('accord');
    }
    if(mode==='temoin'){
      local=await witness(pair);
      say('Témoin local. En jeu à pied, présence prévue pendant 18 s, puis absence de 6 s, en boucle.');
    }else{
      const host=await io.ask(slot?'Adresse IP de l’hôte. Vide pour ce PC.':'Adresse IP locale de ce PC pour écouter. Vide pour ce PC seul.');
      const port=Number(await io.ask('Port TCP commun, 42622 par défaut.')||42622);
      const consent=host&&host!=='127.0.0.1'&&host!=='::1'?
        await io.ask('Utilise une liaison privée déjà joignable. Tape RESEAU pour autoriser cette session avec cet autre PC.'):'';
      const opts=config(host,port,consent);
      if(short&&opts.allowRemote)throw Error('accord');
      say('Invitation publique temporaire à échanger en privé avec la bonne personne sur un canal vérifié.');
      say(mode+'-'+d.invitation());
      const input=await io.ask('Colle l’invitation du partenaire, en une seule ligne.');
      if(!input.startsWith(mode+'-CM02.2.'+(slot^1)+'.'))throw Error('invitation');
      const ticket=input.slice(mode.length+1);
      const connect=async()=>{
        if(closing||d.connected||connecting)return;
        connecting=true;
        try{await d.connect(ticket,opts);}
        catch(e){
          if(!closing){
            if(e.message!=='connect')rejectEnd(e);
            else {say('Hôte indisponible. Nouvelle tentative dans 3 secondes.');retry=setTimeout(connect,3000);}
          }
        }finally{connecting=false;}
      };
      const join=async()=>{
        if(slot){
          d.on('down',()=>{if(!closing){clearTimeout(retry);retry=setTimeout(connect,1200);}});
          await connect();
        }else{
          await d.listen(ticket,opts);say('En écoute pour le seul invité choisi.');
        }
      };
      if(mode==='partie'){
        // Subscribe before either side starts its handshake. The first TCP
        // connection (or a failed retry) is not an authenticated admission.
        let release;
        const admission=new Promise(resolve=>{release=resolve;d.once('up',release);});
        say('En attente du partenaire pendant 120 s. Ctrl+C pour annuler avant de lancer le jeu.');
        timeout=setTimeout(()=>rejectEnd(Error('admission')),120000);
        try{
          await Promise.race([join().then(()=>admission),end]);
        }finally{
          clearTimeout(timeout);
          d.off('up',release);
        }
        if(!d.connected||!pair.link)throw Error('partenaire');
      }else await join();
    }
    if(closing||pair.stop)throw Error('interruption');
    if(!game)timeout=setTimeout(()=>rejectEnd(Error('delai')),short?18000:180000);
    else {
      begin=true;
      say('Contrôle du paquet et création du profil isolé. Ferme le jeu normalement à la fin.');
      engine.start(ctx,()=>!closing&&!pair.stop&&(mode!=='partie'||d.connected))
        .then(()=>{report.jeuLance=true;resolveEnd();},rejectEnd);
    }
    let count=0;
    const meter=setInterval(()=>{
      const stats=pair.report();
      say('Envois',stats.transport.sent,'· reçus',stats.rx,'· poses préparées',stats.written,'· retraits',stats.removed,'·',pair.range);
      if(game&&++count===12&&!stats.tx)say('Aucune pose locale échangée. Vérifie la liaison et le passage en jeu libre à pied.');
    },5000);
    try{await end;}finally{clearInterval(meter);}
    report.resultat=game&&(!pair.stats.tx||!pair.stats.written)?'sans échange complet':'terminé';
    if(!game&&(!pair.stats.rx||!pair.stats.written))throw Error('simulation');
  }catch(e){report.resultat='interrompu';throw e;}
  finally{
    process.off('SIGINT',abort);process.off('SIGTERM',abort);
    report.fin=new Date().toISOString();report.relais=pair.report();
    if(local)report.temoin=local.stats;
    close();if(guardProc){await guardProc.close();report.presence=guardProc.status();}
    if(game){
      const m=report.module=await require('./analyse.cjs').inspectLog(ctx.dir);
      if(!m||!m.module_actif)say('Activation du module non confirmée dans le journal.');
      else{
        say('Cycles avec pose appliquée',m.premiere_pose_appliquee,'· retraits confirmés',m.retrait_confirme);
        if(m.blocage)say('Retrait ou identité incertain. Emplacement bloqué par précaution.');
      }
    }
    if(report.presence?.failed)report.resultat='garde refusée';
    fs.writeFileSync(path.join(ctx.dir,'bilan.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
    say('Bilan local dans sessions/'+path.basename(ctx.dir)+'/bilan.json');
    if(report.presence?.failed)throw Error('garde');
  }
  if(game&&!report.relais.tx)throw Error('aucune');
  if(game&&!report.relais.written)throw Error('isole');
  if(!game)say('Diagnostic terminé. Mouvements simulés reçus des deux côtés à confirmer dans les deux bilans.');
}
const errors={
  admission:'Après 120 s sans partenaire admis, le jeu reste fermé. Vérifie la liaison et échange de nouvelles invitations.',
  partenaire:'Le partenaire a quitté la liaison avant le lancement. Le jeu reste fermé.',
  usage:'Utilise node duo.cjs controle, hote temoin, hote diagnostic, invite diagnostic, hote partie ou invite partie.',
  aucune:'Aucune pose locale transmise. Contrôle le chargement du module, la liaison et le passage à pied.',
  isole:'Aucune pose distante préparée. Vérifie la liaison et les deux profils.',
  hote:'L’hôte de test n’a pas terminé normalement. Vérifie les prérequis locaux.',
  occupe:'Une session HNH est déjà active. Ferme-la normalement avant de réessayer.',
  saisie:'Saisie interrompue.',accord:'Essai annulé.',invitation:'Invitation incorrecte ou mode différent.',
  endpoint:'Adresse ou port incorrect.',listen:'Adresse ou port indisponible.',console:'La partie exige une console locale interactive.',
  compilation:'Les modules ne correspondent pas à leur inventaire de compilation.',paquet:'Les fichiers de la coop locale ne correspondent pas à la version attendue.',
  version:'Version du jeu incompatible.',simulation:'Aucune simulation réciproque validée.',delai:'Délai de diagnostic dépassé.',
  garde:'Présence non validée. Session fermée.',identity:'OpenSSL de Git pour Windows est nécessaire.',
  interruption:'Arrêt du relais demandé.',relais:'Relais local arrêté.'
};
module.exports={run,config};
if(require.main===module){
  process.exitCode=1;
  run(process.argv.slice(2)).then(()=>{process.exitCode=0;},e=>{console.error(errors[e.message]||'Échec local. Vérifie les dépendances, les profils et les modules compilés.');});
}
