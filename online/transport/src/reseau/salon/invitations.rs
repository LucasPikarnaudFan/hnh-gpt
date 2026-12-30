// SPDX-License-Identifier: GPL-3.0-or-later
//! Notifications directes entre deux launchers. Une écoute uniquement sur demande, sans
//! annuaire. Le jeu possède déjà la prise de l'hôte sur le relais. L'expéditeur emploie
//! une prise éphémère et signe son identité de transport, le destinataire et le code.
//! Le destinataire garde sa propre prise jusqu'à l'arrêt du service avant une partie.
use super::{Route, appeler, code, code_faux, mon_adresse, ouvrir_bout};
use hnh_contrat::{Chemin, JoueurId, Refus};
use hnh_social::{Amis, Blocages};
use iroh::endpoint::{Incoming, IncomingAddr};
use iroh::{EndpointAddr, EndpointId, SecretKey, Signature};
use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use tokio::time::timeout;

const ALPN: &[u8] = b"hnh/invitation/1";
const CODE_MAX: usize = 512;
const SIG: usize = 64;
const DELAI: Duration = Duration::from_secs(8);

// Les noms affichés viennent exclusivement de la liste de ce PC. Un blocage
// illisible, une suppression ou une absence d'amitié ferment la porte.
fn ami(social: &Path, autre: JoueurId) -> Result<String, Refus> {
    let a = Amis::ouvrir(social);
    let b = Blocages::ouvrir(social);
    a.lisible()?;
    b.lisible()?;
    if !b.contient(&autre) {
        if let Some((_, nom)) = a.tous().find(|(id, _)| **id == autre) {
            return Ok(nom.to_owned());
        }
    }
    Err(Refus::nouveau("invitation.ami", "Choisis un ami non bloqué."))
}

fn panne() -> Refus {
    Refus::nouveau(
        "invitation.reseau",
        "Les invitations sont indisponibles. Vérifie le relais puis réessaie.",
    )
}

fn absent() -> Refus {
    Refus::nouveau(
        "invitation.absent",
        "Livraison non confirmée. Vérifiez vos listes d’amis et la réception des invitations.",
    )
}

fn preuve(prise: EndpointId, destinataire: EndpointId, code: &str) -> Vec<u8> {
    [ALPN, prise.as_bytes(), destinataire.as_bytes(), code.as_bytes()].concat()
}

fn hote(route: &Route, texte: &str) -> Result<EndpointId, Refus> {
    if texte.is_empty() || texte.len() > CODE_MAX || !texte.is_ascii() {
        return Err(code_faux());
    }
    let i = code::lire(texte).ok_or_else(code_faux)?;
    route.verifier(&i.adresse)?;
    Ok(i.adresse.id)
}

fn destination(route: &Route, id: EndpointId, port_local: Option<u16>) -> Result<EndpointAddr, Refus> {
    let a = EndpointAddr::new(id);
    match (route.chemin, &route.relais, port_local) {
        (Chemin::Relais, Some(r), None) => Ok(a.with_relay_url(r.clone())),
        (Chemin::CePc, None, Some(p)) if p > 0 => Ok(a.with_ip_addr(([127, 0, 0, 1], p).into())),
        _ => Err(panne()),
    }
}

fn executer<T>(f: impl Future<Output = Result<T, Refus>>) -> Result<T, Refus> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| panne())?;
    let resultat = rt.block_on(f);
    rt.shutdown_timeout(Duration::from_millis(500));
    resultat
}

/// Remise au launcher uniquement. Ni entrée en partie, ni confirmation de lecture.
pub fn envoyer(
    route: &Route,
    cle: SecretKey,
    social: &Path,
    destinataire: JoueurId,
    texte: &str,
    port_local: Option<u16>,
) -> Result<(), Refus> {
    if hote(route, texte)? != cle.public() || destinataire == crate::identite::joueur(&cle) {
        return Err(Refus::nouveau(
            "invitation.hote",
            "Seul l’hôte peut inviter un autre joueur dans sa partie.",
        ));
    }
    ami(social, destinataire)?;
    let id = EndpointId::from_bytes(&destinataire.0).map_err(|_| absent())?;
    let vers = destination(route, id, port_local)?;
    executer(async {
        let bout = timeout(DELAI, ouvrir_bout(route, SecretKey::generate(), vec![], 1))
            .await
            .map_err(|_| panne())?
            .map_err(|_| panne())?;
        let remise = timeout(Duration::from_secs(12), async {
            let conn = appeler(&bout, &vers, ALPN).await?;
            if conn.remote_id() != id || ami(social, destinataire).is_err() {
                return None;
            }
            let (mut envoi, mut lecture) = conn.open_bi().await.ok()?;
            let signature = cle.sign(&preuve(bout.id(), id, texte));
            envoi.write_all(&signature.to_bytes()).await.ok()?;
            envoi.write_all(texte.as_bytes()).await.ok()?;
            envoi.finish().ok()?;
            (lecture.read_to_end(1).await.ok()?.as_slice() == [1]).then_some(())
        })
        .await;
        let _ = timeout(Duration::from_millis(500), bout.close()).await;
        remise.ok().flatten().ok_or_else(absent)
    })
}

/// La taille, le chemin du code et l'identité signataire sont contrôlés avant
/// toute lecture des listes sur disque. Un autre client ne peut pas rejouer le
/// même message depuis sa propre prise.
fn verifier(route: &Route, ici: EndpointId, prise: EndpointId, message: &[u8]) -> Option<(JoueurId, String)> {
    let (signature, texte) = message.split_at_checked(SIG)?;
    let texte = std::str::from_utf8(texte).ok()?;
    let de = hote(route, texte).ok()?;
    if ici == de {
        return None;
    }
    de.verify(&preuve(prise, ici, texte), &Signature::from_bytes(signature.try_into().ok()?))
        .ok()?;
    Some((JoueurId(*de.as_bytes()), texte.to_owned()))
}

async fn recevoir(
    entrant: Incoming,
    route: &Route,
    ici: EndpointId,
) -> Option<(iroh::endpoint::Connection, iroh::endpoint::SendStream, JoueurId, String)> {
    let conn = entrant.accept().ok()?.await.ok()?;
    let (retour, mut entree) = conn.accept_bi().await.ok()?;
    let message = entree.read_to_end(SIG + CODE_MAX).await.ok()?;
    let (ami, texte) = verifier(route, ici, conn.remote_id(), &message)?;
    Some((conn, retour, ami, texte))
}

pub enum Etat {
    Pret(Option<u16>),
    Invitation { id: JoueurId, nom: String, code: String },
}

/// Flux fermé ou entrée supplémentaire sur le canal de commande : fin de l'écoute.
/// Les tâches en vol ne gardent aucune copie de la liste des amis.
pub fn ecouter(
    route: &Route,
    cle: SecretKey,
    social: &Path,
    fin: Receiver<()>,
    mut signal: impl FnMut(Etat) -> io::Result<()>,
) -> Result<(), Refus> {
    if !matches!(route.chemin, Chemin::CePc | Chemin::Relais) {
        return Err(panne());
    }
    executer(async {
        let bout = timeout(DELAI, ouvrir_bout(route, cle, vec![ALPN.to_vec()], 1))
            .await
            .map_err(|_| panne())?
            .map_err(|_| panne())?;
        let ici = bout.id();
        let mut actifs = tokio::task::JoinSet::new();
        let mut recent = BTreeMap::new();
        let mut arret = tokio::time::interval(Duration::from_millis(100));
        let termine = || !matches!(fin.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty));
        let pret = mon_adresse(route, &bout);
        tokio::pin!(pret);
        let a = loop {
            tokio::select! {
                resultat=&mut pret => break resultat.map_err(|_|panne())?,
                _=arret.tick()=>if termine(){return Ok(());}
            }
        };
        signal(Etat::Pret(a.ip_addrs().next().map(|x| x.port()))).map_err(|_| panne())?;
        loop {
            tokio::select! {
                _=arret.tick()=>if termine(){break;},
                entree=bout.accept()=>{
                    let Some(entrant)=entree else {return Err(panne())};
                    let permis=match entrant.remote_addr(){
                        IncomingAddr::Ip(a)=>route.chemin==Chemin::CePc && a.ip().is_loopback(),
                        IncomingAddr::Relay{..}=>route.chemin==Chemin::Relais,
                        _=>false,
                    };
                    if !permis || actifs.len()>=8 {entrant.ignore();continue;}
                    let chemin=route.clone();
                    actifs.spawn(async move{timeout(Duration::from_secs(4),recevoir(entrant,&chemin,ici)).await.ok().flatten()});
                }
                fini=actifs.join_next(),if !actifs.is_empty()=>{
                    let Some(Ok(Some((conn,mut retour,id,code))))=fini else {continue};
                    if termine(){break;}
                    recent.retain(|_,t:&mut Instant|t.elapsed()<Duration::from_secs(8));
                    if recent.contains_key(&id) || recent.len()>=8 {continue;}
                    let Ok(nom)=ami(social,id) else {continue};
                    signal(Etat::Invitation{id,nom,code}).map_err(|_|panne())?;
                    recent.insert(id,Instant::now());
                    actifs.spawn(async move {
                        let _=timeout(Duration::from_secs(1),async {
                            if retour.write_all(&[1]).await.is_ok() && retour.finish().is_ok(){let _=retour.stopped().await;}
                        }).await;
                        drop(conn);
                        None
                    });
                }
            }
        }
        actifs.abort_all();
        let _ = timeout(Duration::from_millis(500), bout.close()).await;
        Ok(())
    })
}
