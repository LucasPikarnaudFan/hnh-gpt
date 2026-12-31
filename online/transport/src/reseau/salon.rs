// SPDX-License-Identifier: GPL-3.0-or-later
//! La partie avec une seance. Chaque liaison est prouvee par la cle du joueur, et l'invite y ouvre deux flux : le premier porte les
//! `Paquet`, le second, une fois l'hote d'accord, le canal rapide (la poignee de la version 1, a la place que la seance a donnee).
//! Les invites se relient aussi entre eux, pour les `Paquet` : l'hote peut alors changer sans que personne ne sorte.
//! `gens`, `porte` et `lignes` se prennent seuls, jamais avec `liens` ni `noyau`.

pub(crate) mod club;
pub mod invitations;

use super::*;
use crate::porte::{Porte, Reseau};
use crate::{adresses, paquets};
use hnh_contrat::{Chemin, EDITION, FicheSession, JoueurId, PLACES_FIXES, Paquet, Refus, ecrire_ligne, nom_propre};
use iroh::dns::DnsResolver;
use iroh::endpoint::{BindOpts, IncomingAddr, QuicTransportConfig, presets};
use iroh::{EndpointId, RelayMode, RelayUrl, TransportAddr};
use serde_json::json;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::atomic::AtomicUsize;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::sleep;

pub(super) const ALPN: &[u8] = b"hnh/en-ligne/2";
/// Magie, edition de HNH, version du canal rapide, secret de l'invitation. Sa forme ne change jamais : c'est elle qui permet de dire non proprement.
const SALUT: usize = 28;
const MAGIE: &[u8; 4] = b"HNH2";
/// Secondes : un visiteur muet, puis un hote qui ne repond pas.
const PREMIER_MOT: u64 = 10;
const PATIENCE: u64 = 900;
/// Entre deux essais d'appel : cela, puis le double, jusqu'a quatre secondes.
const COURTE: Duration = Duration::from_millis(250);
/// L'hote a ferme sa liaison : ce qui etait deja arrive ici se lit encore, au plus pendant ce temps.
const LIRE_LA_FIN: Duration = Duration::from_secs(2);
/// Retrouver quelqu'un qu'on vient de perdre. Une poignee commencee pendant la coupure ne redit ses paquets qu'apres une, deux, puis quatre
/// secondes : en recommencer une courte le retrouve une seconde apres le retour de la ligne. La longue reste, pour une ligne lente.
const RETROUVER: [Duration; 4] = [Duration::from_secs(2), Duration::from_secs(2), Duration::from_secs(3), POIGNEE];
/// Apres ce temps sans lui, on ne se presse plus.
const PRESSE: Duration = Duration::from_secs(60);
/// Celui qui n'est pas le premier a appeler laisse ce temps a l'autre.
const APRES_LUI: Duration = Duration::from_secs(3);
/// Deja dedans, une liaison coupee s'essaie encore un quart d'heure : l'hote dont le jeu s'est arrete revient avec le meme code.
const RETOUR: Duration = Duration::from_secs(PATIENCE);
/// En attente d'envoi : tant de paquets, et tant d'octets. Au-dela, l'autre ne suit plus : sa liaison est coupee, et il rattrape en revenant.
const FILE: usize = 1024;
const FILE_OCTETS: usize = 24 << 20;
/// « Un ami n'a pas pu entrer » : une fois par minute au plus, meme s'il insiste.
const REDIRE_VERSION_MS: u64 = 60_000;
/// Ce qu'un invite peut nous faire garder (`paquets::poids`) : un mega-octet d'un coup, puis 256 Ko par seconde. Au-dela, il attend.
const LU_COUP: f64 = 1_048_576.0;
const LU_PAR_S: f64 = 262_144.0;
/// Et l'hote : son etat et une copie de campagne d'un coup, puis 512 Ko par seconde.
const HOTE_COUP: f64 = 100_663_296.0;
const HOTE_PAR_S: f64 = 524_288.0;
/// Un seul fait. Le registre en garde quelques milliers.
const FAIT_POIDS: usize = 64 * 1024;
/// Un morceau d'envoi, et le temps qu'il a pour partir : c'est plus que la plus longue pause d'un PC qui lit a son rythme.
const ENVOI: usize = 64 * 1024;
const MUETTE: Duration = Duration::from_secs(30);
/// Places que le reseau laisse dans la file de la seance : une demande du joueur, « faire sortir », passe toujours.
const RESERVE: usize = 64;
const DITES_MAX: usize = 64;
const DITES_PAR_JOUEUR: usize = 16;
const LIGNES_MAX: usize = 8192;
// Le code principal ne dure que le temps de ce salon, sous cette autorité.


// ---- par ou passer ----

/// Le chemin choisi par le joueur : ce PC seul, sauf par `choisir`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Route {
    chemin: Chemin,
    relais: Option<RelayUrl>,
}

impl Route {
    /// `local` : `HNH_ONLINE_LOCAL=1`. Rien ne sort alors de ce PC, meme avec l'accord du joueur.
    pub fn choisir(chemin: Chemin, relais: Option<&str>, local: bool) -> Result<Self, Refus> {
        // Pour les essais : un relais de ce PC. Rien ne sort non plus.
        let d_ici = local && chemin == Chemin::Relais && relais.is_some_and(club::relais_d_ici);
        if local && chemin != Chemin::CePc && !d_ici {
            return Err(Refus::nouveau("chemin.interdit", "Ce PC est réglé pour rester en local. Rien n'est sorti."));
        }
        let relais = match (chemin, relais) {
            (Chemin::Relais, Some(r)) if (d_ici || r.starts_with("https://")) && r.len() <= 120 => r.parse().ok(),
            _ => None,
        };
        if chemin == Chemin::Relais && relais.is_none() {
            return Err(Refus::nouveau("relais.faux", "L'adresse du relais est mal écrite."));
        }
        Ok(Self { chemin, relais })
    }

    /// L'hote de ce code se joint-il par la ? Une seule adresse d'un autre genre, et c'est non.
    fn verifier(&self, a: &EndpointAddr) -> Result<(), Refus> {
        let voulu = chemin_de(a)?;
        // `Direct` accepte aussi un hote de la maison : le joueur a deja dit oui a plus.
        if voulu != self.chemin && (voulu, self.chemin) != (Chemin::Maison, Chemin::Direct) {
            return Err(Refus::nouveau("chemin.autre", format!("Ce code demande un autre chemin. {} Choisis-le dans le launcher si tu es d'accord.", voulu.dit())));
        }
        if a.relay_urls().next() != self.relais.as_ref() {
            return Err(Refus::nouveau("relais.autre", "Ce code passe par un autre relais que celui que tu as accepté."));
        }
        Ok(())
    }
}

fn chemin_de(a: &EndpointAddr) -> Result<Chemin, Refus> {
    let toutes = |c| a.ip_addrs().all(|s| s.port() != 0 && adresses::permise(c, s.ip()));
    match (a.relay_urls().count(), a.ip_addrs().count()) {
        (1, 0) => Ok(Chemin::Relais),
        (0, 1..) => [Chemin::CePc, Chemin::Maison, Chemin::Direct].into_iter().find(|c| toutes(*c)).ok_or_else(code_faux),
        _ => Err(code_faux()),
    }
}

fn code_faux() -> Refus {
    Refus::nouveau("code.faux", "Ce code est incomplet ou mal recopié. Recopie-le en entier.")
}

/// Ce qu'un code demande, pour le dire au joueur avant son clic : le chemin, et l'adresse du relais s'il y en a un.
pub fn chemin_du_code(texte: &str) -> Result<(Chemin, Option<String>), Refus> {
    let a = code::lire(texte).ok_or_else(code_faux)?.adresse;
    Ok((chemin_de(&a)?, a.relay_urls().next().map(|r| r.to_string())))
}

/// Une adresse dite par quelqu'un de la partie (`mon_adresse_dite`), pas un code que son hote donne a ses amis.
pub fn sans_secret(texte: &str) -> bool {
    code::lire(texte).is_some_and(|i| i.secret == [0; 16])
}

/// L'hote qui a ecrit ce code. La liaison le prouvera : personne ne peut repondre a sa place.
pub fn hote_du_code(texte: &str) -> Result<JoueurId, Refus> {
    Ok(JoueurId(*code::lire(texte).ok_or_else(code_faux)?.adresse.id.as_bytes()))
}

/// Une prise selon la route, et rien de plus : ni annuaire, ni relais que le joueur n'a pas choisi.
pub(super) async fn ouvrir_bout(route: &Route, cle: SecretKey, alpns: Vec<Vec<u8>>, flux: u32) -> Result<Endpoint, String> {
    ouvrir_bout_sur(route, cle, alpns, flux, 0).await
}

/// `prise` : sur ce PC seulement, la meme qu'avant ; 0 : n'importe laquelle.
async fn ouvrir_bout_sur(route: &Route, cle: SecretKey, alpns: Vec<Vec<u8>>, flux: u32, prise: u16) -> Result<Endpoint, String> {
    let dit = |e: &dyn std::fmt::Display| e.to_string();
    let duree = Duration::from_secs(8).try_into().map_err(|_| "duree".to_string())?;
    let reglage = QuicTransportConfig::builder()
        .max_idle_timeout(Some(duree))
        .keep_alive_interval(Duration::from_secs(1))
        .max_concurrent_bidi_streams(flux.into())
        .max_concurrent_uni_streams(0u32.into())
        // Apres un trou de reseau, seuls les etats les plus neufs partent encore.
        .datagram_send_buffer_size(16 * 1024)
        .build();
    // Aucun nom a chercher, sauf celui du relais ; et alors par les reglages de ce PC, jamais par un annuaire public.
    let noms = DnsResolver::builder();
    let noms = if route.relais.is_some() { noms.with_system_defaults() } else { noms };
    let mut b = Endpoint::builder(presets::Minimal)
        .secret_key(cle)
        .relay_mode(route.relais.clone().map_or(RelayMode::Disabled, |r| RelayMode::custom([r])))
        .clear_address_lookup()
        .dns_resolver(noms.disable_fallback().build())
        .clear_ip_transports()
        .transport_config(reglage)
        .alpns(alpns);
    match route.chemin {
        Chemin::CePc => b = b.bind_addr(SocketAddr::from(([127, 0, 0, 1], prise))).map_err(|e| dit(&e))?,
        Chemin::Maison => {
            let ici = adresses::a_donner(Chemin::Maison, &adresses::de_ce_pc().map_err(|e| dit(&e))?);
            if ici.is_empty() {
                return Err("ce PC n'est relié à aucun réseau de la maison".into());
            }
            for i in ici {
                let seule = BindOpts::default().set_prefix_len(i.prefixe).set_is_required(false).set_is_default_route(false);
                b = b.bind_addr_with_opts(SocketAddr::new(i.ip, 0), seule).map_err(|e| dit(&e))?;
            }
        }
        Chemin::Direct => {
            b = b.bind_addr("0.0.0.0:0").map_err(|e| dit(&e))?;
            b = b.bind_addr_with_opts("[::]:0", BindOpts::default().set_is_required(false)).map_err(|e| dit(&e))?;
        }
        // Aucune prise directe : iroh en profiterait pour montrer l'adresse aux autres joueurs.
        Chemin::Relais => {}
    }
    netwatch::garder_les_prises(true);
    let ouverte = b.bind().await;
    netwatch::garder_les_prises(false);
    ouverte.map_err(|e| dit(&e))
}

/// Le seul moyen de parler le premier : nos prises ne connaissent que ceux d'ici, et ceux qui leur ont parle (`netwatch::garder_les_prises`).
pub(super) async fn appeler(bout: &Endpoint, vers: &EndpointAddr, alpn: &[u8]) -> Option<Connection> {
    vers.ip_addrs().for_each(|a| netwatch::appeler(*a));
    bout.connect(vers.clone(), alpn).await.ok()
}

/// Ce que l'hote met dans ses codes.
async fn mon_adresse(route: &Route, bout: &Endpoint) -> Result<EndpointAddr, String> {
    let mut a = EndpointAddr::new(bout.id());
    let prises = bout.bound_sockets();
    match route.chemin {
        Chemin::CePc | Chemin::Maison => {
            for s in prises.into_iter().filter(|s| adresses::permise(route.chemin, s.ip())).take(code::ADRESSES_MAX) {
                a = a.with_ip_addr(s);
            }
        }
        Chemin::Direct => {
            let toutes = adresses::a_donner(Chemin::Direct, &adresses::de_ce_pc().map_err(|e| e.to_string())?);
            for i in toutes.into_iter().take(code::ADRESSES_MAX) {
                if let Some(p) = prises.iter().find(|p| p.is_ipv4() == i.ip.is_ipv4()) {
                    a = a.with_ip_addr(SocketAddr::new(i.ip, p.port()));
                }
            }
        }
        Chemin::Relais => {
            timeout(Duration::from_secs(10), bout.online()).await.map_err(|_| "le relais ne répond pas")?;
            a = route.relais.iter().fold(a, |a, r| a.with_relay_url(r.clone()));
        }
    }
    if a.addrs.is_empty() { Err("ce PC n'a aucune adresse par ce chemin".into()) } else { Ok(a) }
}

// ---- la partie, vue de la seance ----

/// Ce que la seance apprend.
#[derive(Debug)]
pub enum Nouvelle {
    /// Cette cle est prouvee, et sa liaison sert.
    Relie(JoueurId),
    Delie(JoueurId),
    Paquet(JoueurId, Paquet),
    /// Une ligne du jeu, deja decoupee : le module, puis la demande.
    Demande(String, serde_json::Value),
}

#[derive(Debug)]
pub enum Cote {
    /// Places en tout, et ceux que ce joueur ne laisse jamais entrer.
    /// `suite` : le code de la partie d'avant, si le jeu s'est arrete d'un coup ; ses amis reviennent avec.
    Hote { places: u8, bloques: Vec<JoueurId>, suite: Option<String> },
    /// `revient` : il y etait deja quand son jeu s'est arrete.
    Invite { code: String, bloques: Vec<JoueurId>, revient: bool },
}

/// Un autre PC, relie.
struct Lie {
    conn: Connection,
    /// Change a chaque liaison.
    numero: u32,
    /// Vide : on ne lui ecrit plus, et la liaison se ferme quand tout est parti.
    envoi: Option<mpsc::Sender<Vec<u8>>>,
    /// Octets qui attendent dans cette file.
    en_file: Arc<AtomicUsize>,
    invitation: Option<u32>,
    /// Chez l'hote : sa place au canal rapide, une fois admis.
    place: Option<usize>,
}

pub(super) struct Salon {
    moi: JoueurId,
    cle: SecretKey,
    route: Route,
    places: u8,
    /// L'hote du code, seul a qui l'invitation se montre ; chez celui qui ouvre la partie, lui-meme.
    premier: JoueurId,
    /// L'hote du moment, selon la session. Change sous le verrou `liens`.
    hote: watch::Sender<JoueurId>,
    /// Chez un invite : sans l'hote, son joueur peut continuer de son cote ; et l'hote l'a deja laisse entrer.
    suite: AtomicBool,
    entre: AtomicBool,
    /// Ou appeler chacun : l'hote du code, puis ceux que l'hote du moment voit.
    carnet: Mutex<BTreeMap<JoueurId, EndpointAddr>>,
    /// Les adresses que l'hote nous a dites : bornees, pour qu'il ne nous fasse pas appeler tout internet.
    dites: Mutex<Vec<(JoueurId, SocketAddr)>>,
    /// Le numero du code montre au joueur ; 0 : aucun.
    numero: AtomicU32,
    porte: Mutex<Porte>,
    gens: Mutex<BTreeMap<JoueurId, Lie>>,
    liaisons: AtomicU32,
    nouvelles: mpsc::Sender<Nouvelle>,
    /// La seance n'a pas fini de traiter ce qu'elle y a pris.
    lit: AtomicBool,
    adresse: Mutex<Option<EndpointAddr>>,
    /// Chez l'invite : ce que l'hote a dit en fermant.
    mot: Mutex<Option<Refus>>,
    /// Vers le jeu ; vrai : trop de lignes, certaines sont perdues.
    lignes: Mutex<(VecDeque<String>, bool)>,
    /// La seance a dit au revoir a tous.
    rangee: AtomicBool,
    /// Chez un hote qui reprend sa partie : le secret d'avant, pour le premier code seulement.
    secret_d_avant: Mutex<Option<[u8; 16]>>,
    /// Et sa prise d'avant, sur ce PC seulement : le code la nomme.
    prise_d_avant: u16,
    /// Le HNH Club de ce PC, qui se sert de la même prise.
    club: Mutex<club::Suivi>,
    /// Ou est gardee la partie a reprendre (`reprise`). Le joueur s'en va : elle s'efface dans l'instant, meme si le jeu se ferme aussitot.
    gardee: Mutex<Option<std::path::PathBuf>>,
    /// La derniere fois que mon joueur a su qu'un ami n'a pas le meme HNH.
    autre_version: Mutex<Option<u64>>,
}

impl Salon {
    pub(super) async fn ouvrir_ma_prise(&self, alpns: Vec<Vec<u8>>) -> Result<Endpoint, String> {
        ouvrir_bout_sur(&self.route, self.cle.clone(), alpns, 2, self.prise_d_avant).await
    }
}

/// Compte dans la file de la porte tant qu'il existe.
struct Tour(Arc<Partie>, Reseau);
impl Drop for Tour {
    fn drop(&mut self) {
        verrou(&self.0.salon().porte).partir(self.1);
    }
}

impl Partie {
    /// Une partie dont `seance` tient les regles, sur un fil a elle : elle rend la main quand `finie()` est vrai.
    /// Hors de 127.0.0.1, la route porte deja l'accord du joueur.
    pub fn avec_seance<F>(mut reglages: Reglages, cote: Cote, route: Route, cle: SecretKey, seance: F) -> Result<Arc<Self>, Refus>
    where
        F: FnOnce(&Arc<Partie>, mpsc::Receiver<Nouvelle>) -> Result<(), String> + Send + 'static,
    {
        reglages.local = route.chemin == Chemin::CePc;
        if !reglages.local {
            (reglages.perte, reglages.retard_ms) = (0, 0);
        }
        let moi = crate::identite::joueur(&cle);
        let (mut secret_d_avant, mut prise_d_avant, mut deja) = (None, 0, false);
        let (hote, places, bloques, secret, vers) = match cote {
            Cote::Hote { places, bloques, suite } => {
                // Seulement un code a moi : celui d'un autre, ou d'une autre identite, ne vaudrait rien.
                if let Some(i) = suite.and_then(|t| code::lire(&t)).filter(|i| JoueurId(*i.adresse.id.as_bytes()) == moi && route.verifier(&i.adresse).is_ok()) {
                    prise_d_avant = if route.chemin == Chemin::CePc { i.adresse.ip_addrs().next().map_or(0, SocketAddr::port) } else { 0 };
                    secret_d_avant = Some(i.secret);
                }
                (true, places, bloques, hasard16(), None)
            }
            Cote::Invite { code, bloques, revient } => {
                deja = revient;
                let i = code::lire(&code).ok_or_else(code_faux)?;
                route.verifier(&i.adresse)?;
                (false, JOUEURS as u8, bloques, i.secret, Some(i.adresse))
            }
        };
        let premier = vers.as_ref().map_or(moi, |a| JoueurId(*a.id.as_bytes()));
        let (nouvelles, recues) = mpsc::channel(256);
        let salon = Salon {
            moi,
            cle,
            route,
            places,
            premier,
            hote: watch::Sender::new(premier),
            suite: AtomicBool::new(false),
            entre: AtomicBool::new(deja),
            carnet: Mutex::new(vers.into_iter().map(|a| (premier, a)).collect()),
            dites: Mutex::default(),
            numero: AtomicU32::new(0),
            porte: Mutex::new(Porte::nouvelle(bloques)),
            gens: Mutex::default(),
            liaisons: AtomicU32::new(0),
            nouvelles,
            lit: AtomicBool::new(false),
            adresse: Mutex::default(),
            mot: Mutex::default(),
            lignes: Mutex::default(),
            rangee: AtomicBool::new(false),
            secret_d_avant: Mutex::new(secret_d_avant),
            prise_d_avant,
            club: Mutex::default(),
            gardee: Mutex::default(),
            autre_version: Mutex::default(),
        };
        let travail = move |p: &Arc<Partie>| {
            // Meme si la seance tombe, le reseau n'attend pas pour rien.
            struct Range(Arc<Partie>);
            impl Drop for Range {
                fn drop(&mut self) {
                    let s = self.0.salon();
                    verrou(&s.gens).values_mut().for_each(|l| l.envoi = None);
                    s.rangee.store(true, SeqCst);
                }
            }
            let _range = Range(p.clone());
            seance(p, recues)
        };
        Self::nouvelle(reglages, hote, secret, Some(salon)).partir(None, Some(Box::new(travail))).map_err(|s| Refus::nouveau("panne", s.texte(false)))
    }

    fn salon(&self) -> &Salon {
        self.salon.as_ref().expect("une partie avec seance")
    }
    pub fn a_une_seance(&self) -> bool {
        self.salon.is_some()
    }
    pub fn moi(&self) -> JoueurId {
        self.salon().moi
    }
    pub fn est_hote(&self) -> bool {
        self.hote.load(SeqCst)
    }
    pub(super) fn hote_du_moment(&self) -> JoueurId {
        *self.salon().hote.borrow()
    }
    fn relie_a(&self, qui: &JoueurId) -> bool {
        verrou(&self.salon().gens).contains_key(qui)
    }
    /// Millisecondes depuis l'ouverture.
    pub fn ms(&self) -> u64 {
        self.ms_justes() as u64
    }

    // ---- ce que la seance fait faire ----

    pub fn envoyer(&self, vers: &JoueurId, p: &Paquet) {
        let o = match paquets::ecrire(p) {
            Ok(o) => o,
            // Un etat trop gros pour partir : mieux vaut le lui dire que le laisser dedans avec un trou.
            Err(r) => return self.renvoyer(vers, r),
        };
        let mut gens = verrou(&self.salon().gens);
        let Some(l) = gens.get_mut(vers) else { return };
        let Some(e) = &l.envoi else { return };
        let trop = l.en_file.fetch_add(o.len(), SeqCst) > FILE_OCTETS;
        if trop || matches!(e.try_send(o), Err(mpsc::error::TrySendError::Full(_))) {
            l.conn.close(COUPURE.into(), b"trop lent");
        }
    }
    /// Lui dire pourquoi, puis couper.
    pub fn renvoyer(&self, vers: &JoueurId, refus: Refus) {
        if let Ok(o) = paquets::ecrire(&Paquet::Ferme(refus.clone()))
            && let Some(l) = verrou(&self.salon().gens).get_mut(vers)
        {
            let _ = l.envoi.as_ref().map(|e| e.try_send(o));
        }
        self.couper(vers, refus);
    }
    /// Garde cette partie pour plus tard, sauf si son joueur vient de la quitter. La main passee, elle vit chez un autre : il peut y revenir.
    pub(crate) fn garder_la_reprise(&self, racine: &std::path::Path, ordre: &hnh_contrat::Ordre) -> bool {
        let mut ici = verrou(&self.salon().gardee);
        if self.finie() || (self.depart_voulu() && self.est_hote()) {
            return false;
        }
        *ici = Some(racine.to_owned());
        crate::reprise::garder(racine, ordre)
    }
    /// Celle d'avant est la : elle s'efface aussi si le joueur s'en va avant qu'elle soit regardee.
    pub(crate) fn a_une_reprise(&self, racine: &std::path::Path) {
        *verrou(&self.salon().gardee) = Some(racine.to_owned());
    }
    pub fn oublier_la_reprise(&self) {
        if let Some(r) = self.salon.as_ref().and_then(|s| verrou(&s.gardee).take()) {
            crate::reprise::oublier(&r);
        }
    }
    /// Une fois parti ce qui est deja ecrit.
    pub fn couper(&self, vers: &JoueurId, refus: Refus) {
        let s = self.salon();
        if !self.est_hote() && *vers == self.hote_du_moment() {
            verrou(&s.mot).get_or_insert(refus);
        }
        if let Some(l) = verrou(&s.gens).get_mut(vers) {
            l.envoi = None;
        }
    }
    /// L'hote a dit oui : son invitation est consommee, et il reviendra d'une coupure sans elle.
    pub fn admettre(&self, qui: &JoueurId) {
        let s = self.salon();
        let invitation = verrou(&s.gens).get(qui).and_then(|l| l.invitation);
        verrou(&s.porte).admettre(*qui, invitation);
    }
    /// Dehors jusqu'a la fin de la partie, ou pour toujours (`bloque`). Le code avec lequel il est entre ne vaut plus : une autre cle suffirait
    /// pour revenir sous un autre nom. Si c'etait celui de la partie, un neuf le remplace.
    pub fn exclure(&self, qui: &JoueurId, bloque: bool) {
        let s = self.salon();
        let sien = {
            let mut porte = verrou(&s.porte);
            if bloque { porte.bloquer(*qui) } else { porte.exclure(*qui) }
        };
        if let Some(numero) = sien {
            let de_la_partie = numero == s.numero.load(SeqCst);
            self.fermer_un_code(numero);
            if de_la_partie {
                let _ = self.donner_un_code(false);
            }
        }
    }
    fn fermer_un_code(&self, numero: u32) {
        if self.annuler(numero) {
            self.dire_au_jeu(ecrire_ligne("invitation", &json!({"k": "fermee", "numero": numero})).unwrap_or_default());
        }
    }
    /// Chez l'hote, avant d'envoyer `Admis` : qui est a quelle place du canal rapide. Celles qui changent de main sont rendues tout de suite.
    pub fn asseoir(&self, avant: &[Option<JoueurId>; JOUEURS], places: &[Option<JoueurId>; JOUEURS]) {
        self.arbitre.asseoir(places);
        for (qui, l) in verrou(&self.salon().gens).iter_mut() {
            l.place = (0..JOUEURS).find(|&p| places[p].as_ref() == Some(qui));
        }
        let mut liens = verrou(&self.liens);
        for p in (0..JOUEURS).filter(|&p| avant[p].is_some() && avant[p] != places[p]) {
            // La liaison elle-meme est a `couper` : un dernier mot est peut-etre encore en route.
            self.liberer(&mut liens[p], p);
        }
        // Je tiens la partie depuis peu : ceux que j'attends encore et qui n'en sont plus s'en vont tout de suite.
        self.avec(|n, ms| n.attendre(places.map(|q| q.is_some()), ms));
    }
    /// Un code de plus : son numero, et le texte a donner.
    pub fn inviter(&self, secondes: u64, usages: u32) -> Result<(u32, String), Refus> {
        let s = self.salon();
        let adresse = verrou(&s.adresse).clone().filter(|_| self.est_hote()).ok_or_else(|| Refus::nouveau("invitation.hote", "Seul l'hôte d'une partie ouverte peut inviter."))?;
        let secret = hasard16();
        let numero = verrou(&s.porte).inviter(secret, self.ms(), secondes.saturating_mul(1000), usages)?;
        Ok((numero, code::ecrire(&Invitation { adresse, secret })))
    }
    /// Faux : aucun code de ce numero.
    pub fn annuler(&self, numero: u32) -> bool {
        let s = self.salon();
        let oui = verrou(&s.porte).annuler(numero);
        if oui && numero == s.numero.load(SeqCst) {
            verrou(&self.code).clear();
        }
        oui
    }

    // ---- l'hote peut changer ----

    /// La session a un autre hote, a cette place. Les liaisons restent, le canal rapide repart, vers lui ou chez moi. La partie continue : le noyau garde
    /// ce qu'il montre, les voitures, les sieges et l'heure. S'il n'y etait pas encore entre, ou si l'autre ne me connait pas, il repart de rien.
    pub fn changer_d_hote(&self, hote: JoueurId, place: u32) {
        let s = self.salon();
        let ici = hote == s.moi;
        {
            // Sous ce verrou : une poignee en cours avec l'ancien ne posera plus rien.
            let mut liens = verrou(&self.liens);
            for l in liens.iter_mut() {
                l.reveil.notify_one();
                *l = Lien::libre(l.generation + 1);
            }
            self.arbitre.asseoir(&[None; JOUEURS]);
            // Avant le noyau neuf : rien de ce qu'il apportera n'est juge selon l'hote d'avant.
            self.permettre_les_actions(false);
            {
                let (ms, mut noyau) = (self.ms(), verrou(&self.noyau));
                let voulu = PLACES_FIXES && !coupe("HNH_SUITE");
                let garde = voulu && noyau.as_mut().is_some_and(|n| if ici { n.prendre_la_suite(ms) } else { n.suivre(place, ms) });
                if !garde {
                    *noyau = ici.then(|| selon_ce_jeu(self.arbitre.noyau(place, ms)));
                } else if ici {
                    noyau.iter_mut().for_each(|n| self.arbitre.juger(n));
                } else {
                    liens[MOYEU].jeton = SUITE;
                }
            }
            self.hote.store(ici, SeqCst);
            s.hote.send_replace(hote);
        }
        verrou(&s.gens).values_mut().for_each(|l| l.place = None);
        verrou(&self.code).clear();
        self.fermer_un_code(s.numero.swap(0, SeqCst));
        if ici {
            // Le code d'abord : qui me lit « hote » y trouve le neuf. Sans adresse a donner, la partie continue, sans nouveau venu.
            if self.donner_un_code(true).is_err() {
                self.dire(HOTE, Statut::Hote { joueurs: 1 });
            }
        } else {
            self.dire(REJOINT, Statut::Reconnexion);
        }
    }

    /// Ceux de la partie, selon la session : ils se relient entre eux sans invitation. `suite` : sans l'hote, mon joueur peut continuer de son cote.
    pub fn connaitre(&self, eux: &[JoueurId], suite: bool) {
        let s = self.salon();
        s.suite.store(suite, SeqCst);
        let hote = self.hote_du_moment();
        if !self.est_hote() {
            verrou(&s.porte).seulement(eux);
            // Sorti de la partie, il l'est aussi de chez nous.
            verrou(&s.gens).iter_mut().filter(|(q, _)| **q != hote && !eux.contains(q)).for_each(|(_, l)| l.envoi = None);
        }
        verrou(&s.carnet).retain(|q, _| *q == hote || eux.contains(q));
    }

    /// Par ou chacun est relie en ce moment ; rien : pas encore su, ou par le relais.
    pub fn vus(&self) -> Vec<(JoueurId, Option<SocketAddr>)> {
        let ou = |c: &Connection| {
            c.paths().iter().find(|p| p.is_selected()).and_then(|p| match p.remote_addr() {
                TransportAddr::Ip(a) => Some(SocketAddr::new(a.ip().to_canonical(), a.port())),
                _ => None,
            })
        };
        verrou(&self.salon().gens).iter().map(|(q, l)| (*q, ou(&l.conn))).collect()
    }

    /// Le retard de chaque liaison, en millisecondes, par le chemin qu'elle suit en ce moment.
    pub(crate) fn retards(&self) -> Vec<(JoueurId, u32)> {
        let ms = |c: &Connection| c.paths().iter().find(|p| p.is_selected()).map(|p| u32::try_from(p.rtt().as_millis()).unwrap_or(u32::MAX));
        verrou(&self.salon().gens).iter().filter_map(|(q, l)| Some((*q, ms(&l.conn)?))).collect()
    }

    /// Ou me trouver, pour ceux de la partie : ce que diraient mes codes, sans aucun secret. Seul quelqu'un qui y est deja entre s'en sert, sa cle le
    /// prouve ; pour un autre, ce n'est qu'une adresse. Rien : pas encore connue.
    pub(crate) fn mon_adresse_dite(&self) -> Option<String> {
        let adresse = verrou(&self.salon().adresse).clone()?;
        Some(code::ecrire(&Invitation { adresse, secret: [0; 16] }))
    }

    /// Ce que ce joueur dit de lui-meme : la sienne, par le chemin que mon joueur a choisi, et sans secret. Sinon, rien.
    pub(crate) fn adresse_juste(&self, de: &JoueurId, texte: &str) -> bool {
        code::lire(texte).is_some_and(|i| i.secret == [0; 16] && i.adresse.id.as_bytes() == &de.0 && self.salon().route.verifier(&i.adresse).is_ok())
    }

    /// L'hote dit ou il voit ce joueur. Suivi seulement par le chemin que mon joueur a choisi.
    pub fn noter(&self, qui: JoueurId, ou: Option<SocketAddr>) {
        let s = self.salon();
        let Ok(id) = EndpointId::from_bytes(&qui.0) else { return };
        let a = match (ou, &s.route.relais) {
            (Some(a), None) => EndpointAddr::new(id).with_ip_addr(a),
            (None, Some(r)) => EndpointAddr::new(id).with_relay_url(r.clone()),
            _ => return,
        };
        if qui == s.moi || s.route.verifier(&a).is_err() {
            return;
        }
        if let Some(ou) = ou.map(|o| (qui, o)) {
            let mut dites = verrou(&s.dites);
            if !dites.contains(&ou) {
                if dites.len() >= DITES_MAX || dites.iter().filter(|(q, _)| *q == qui).count() >= DITES_PAR_JOUEUR {
                    return;
                }
                dites.push(ou);
            }
        }
        verrou(&s.carnet).insert(qui, a);
    }

    // ---- les lignes du jeu ----

    /// Faux : trop de demandes en attente.
    pub fn demander(&self, module: String, quoi: serde_json::Value) -> bool {
        self.salon().nouvelles.try_send(Nouvelle::Demande(module, quoi)).is_ok()
    }
    pub fn dire_au_jeu(&self, ligne: String) {
        let mut l = verrou(&self.salon().lignes);
        if l.0.len() >= LIGNES_MAX {
            *l = (VecDeque::new(), true);
        }
        l.0.push_back(ligne);
    }
    /// Vrai une fois : des lignes sont perdues, il faut tout redire.
    pub fn lignes_perdues(&self) -> bool {
        std::mem::take(&mut verrou(&self.salon().lignes).1)
    }
    /// La plus ancienne ; `prendre` dit si elle tient, sinon elle reste.
    pub fn ligne<R>(&self, prendre: impl FnOnce(&str) -> (bool, R)) -> Option<R> {
        let mut l = verrou(&self.salon.as_ref()?.lignes);
        let (prise, r) = prendre(l.0.front()?);
        if prise {
            l.0.pop_front();
        }
        Some(r)
    }

    // ---- les liaisons ----

    async fn apprendre(&self, n: Nouvelle) {
        let vers = &self.salon().nouvelles;
        while vers.capacity() <= RESERVE && !vers.is_closed() {
            sleep(PAS).await;
        }
        let _ = vers.send(n).await;
    }

    /// Une cle, une liaison : la neuve remplace l'ancienne.
    async fn inscrire(&self, qui: JoueurId, conn: &Connection, invitation: Option<u32>) -> (u32, mpsc::Receiver<Vec<u8>>, Arc<AtomicUsize>) {
        let s = self.salon();
        let ((envoi, file), en_file) = (mpsc::channel(FILE), Arc::new(AtomicUsize::new(0)));
        let numero = s.liaisons.fetch_add(1, SeqCst);
        let ancien = verrou(&s.gens).insert(qui, Lie { conn: conn.clone(), numero, envoi: Some(envoi), en_file: en_file.clone(), invitation, place: None });
        if let Some(a) = ancien {
            a.conn.close(COUPURE.into(), b"remplace");
            self.apprendre(Nouvelle::Delie(qui)).await;
        }
        self.apprendre(Nouvelle::Relie(qui)).await;
        (numero, file, en_file)
    }

    /// Qui s'en va le dit toujours, meme si l'autre a referme son flux plus vite.
    fn clore(&self, conn: &Connection, raison: u32) {
        conn.close(if self.finie() { FIN } else { raison }.into(), b"");
    }

    /// Faux : une liaison plus neuve a pris sa suite.
    async fn oublier(&self, qui: JoueurId, numero: u32) -> bool {
        let la_mienne = {
            let mut gens = verrou(&self.salon().gens);
            gens.get(&qui).is_some_and(|l| l.numero == numero) && gens.remove(&qui).is_some()
        };
        if la_mienne {
            self.apprendre(Nouvelle::Delie(qui)).await;
        }
        la_mienne
    }

    /// Ecrit ce que la seance envoie. Elle a fini avec lui : le reste part, puis la liaison se ferme.
    async fn ecrire_paquets(&self, mut flux: SendStream, mut file: mpsc::Receiver<Vec<u8>>, en_file: &AtomicUsize) -> u32 {
        while let Some(o) = file.recv().await {
            for morceau in o.chunks(ENVOI) {
                // Muette dans un sens, elle rendrait tout d'un coup des minutes plus tard : elle se coupe, et se refait.
                if !matches!(timeout(MUETTE, flux.write_all(morceau)).await, Ok(Ok(()))) {
                    return COUPURE;
                }
            }
            en_file.fetch_sub(o.len(), SeqCst);
        }
        let _ = flux.finish();
        let _ = timeout(Duration::from_secs(1), flux.stopped()).await;
        if self.finie() { FIN } else { REFUSE }
    }

    /// Un autre joueur, tant qu'il est relie : ses paquets, et le canal rapide si l'un des deux est l'hote.
    async fn vivre_avec(self: &Arc<Self>, conn: Connection, envoi: SendStream, lecture: RecvStream, qui: JoueurId, invitation: Option<u32>, tour: Option<Tour>) {
        let mon_hote = || !self.est_hote() && qui == self.hote_du_moment();
        let (numero, file, en_file) = self.inscrire(qui, &conn, invitation).await;
        let (parle, admis) = (AtomicBool::new(false), Notify::new());
        let ecoute = self.ecouter(lecture, qui, &parle, &admis);
        tokio::pin!(ecoute);
        let le_reste = async {
            tokio::select! {
                biased;
                r = self.ecrire_paquets(envoi, file, &en_file) => r,
                r = self.patienter(tour, qui, &parle) => r,
                r = self.canal_rapide(&conn, qui, &admis) => r,
                _ = conn.closed() => COUPURE,
            }
        };
        let raison = tokio::select! {
            // Dans cet ordre : le dernier mot de l'hote se lit avant de voir que la liaison est fermee.
            biased;
            r = &mut ecoute => r,
            // Mon hote a ferme, mais ce PC rame et n'a pas tout lu : le nom de celui qui tient la partie est peut-etre dans ce qui reste.
            r = le_reste => if mon_hote() && matches!(conn.close_reason(), Some(ConnectionError::ApplicationClosed(_))) {
                timeout(LIRE_LA_FIN, &mut ecoute).await.unwrap_or(r)
            } else { r },
        };
        let fin = if mon_hote() { timeout(Duration::from_millis(200), conn.closed()).await.ok() } else { None };
        self.clore(&conn, raison);
        let raison = match fin {
            Some(ConnectionError::ApplicationClosed(a)) => u32::try_from(a.error_code.into_inner()).unwrap_or(COUPURE),
            _ => raison,
        };
        // La partie ne finit pour mon joueur qu'une fois lu tout ce que l'hote a dit avant de partir : c'etait peut-etre le nom de celui qui la tient.
        let finirait = raison == FIN && !self.salon().suite.load(SeqCst);
        if self.oublier(qui, numero).await && mon_hote() && (!finirait || self.tout_est_lu(mon_hote).await) && !self.finie() {
            self.sans_hote(raison);
        }
    }

    /// Attend que la seance ait tout lu, et tout traite, deux secondes au plus. Vrai : il est toujours mon hote.
    async fn tout_est_lu(&self, mon_hote: impl Fn() -> bool) -> bool {
        let (s, debut) = (self.salon(), Instant::now());
        // La file d'abord : le mot qu'on n'y voit plus a ete pris, et `lit` est leve depuis avant.
        while (s.nouvelles.capacity() < s.nouvelles.max_capacity() || s.lit.load(SeqCst)) && !self.finie() && debut.elapsed() < Duration::from_secs(2) {
            sleep(PAS).await;
        }
        mon_hote()
    }

    /// Le mot suivant, pour la seance. Aucun : elle a tout traite, celui d'avant compris.
    pub(crate) fn prendre(&self, nouvelles: &mut mpsc::Receiver<Nouvelle>) -> Option<Nouvelle> {
        let lit = &self.salon().lit;
        lit.store(true, SeqCst);
        let n = nouvelles.try_recv().ok();
        lit.store(n.is_some(), SeqCst);
        n
    }

    /// L'hote n'est plus relie : pour de bon, ou le temps qu'il revienne ou soit remplace.
    fn sans_hote(&self, raison: u32) {
        let s = self.salon();
        let refus = verrou(&s.mot).clone();
        match (refus, raison) {
            (Some(r), _) => self.fermer(Statut::Refuse(r.texte)),
            (None, FIN) if !s.suite.load(SeqCst) => self.fermer(Statut::HoteParti),
            (None, REFUSE) => self.fermer(Statut::Refuse("L'hôte a fermé la liaison.".into())),
            (None, FAUTE) => self.fermer(Statut::AutreVersion),
            _ => {
                // Sous ce verrou, comme `changer_d_hote` : je ne tiens pas la partie depuis un instant, sinon ce mot resterait affiche.
                let _liens = verrou(&self.liens);
                if !self.est_hote() {
                    self.dire(REJOINT, Statut::Reconnexion);
                }
            }
        }
    }

    async fn ecouter(&self, mut flux: RecvStream, de: JoueurId, parle: &AtomicBool, admis: &Notify) -> u32 {
        let mon_hote = || !self.est_hote() && de == self.hote_du_moment();
        let droit = |hote| if hote { (HOTE_COUP, HOTE_PAR_S) } else { (LU_COUP, LU_PAR_S) };
        let mut hote = mon_hote();
        let (mut reste, mut vu) = (droit(hote).0, Instant::now());
        loop {
            let (p, poids) = match paquets::lire(&mut flux, mon_hote).await {
                Ok(Some((Paquet::Fait(_), n))) if n > FAIT_POIDS => return self.mal_parle(mon_hote(), paquets::trop_lourd()),
                Ok(Some(lu)) => lu,
                Ok(None) => return COUPURE,
                Err(r) => return self.mal_parle(mon_hote(), r),
            };
            self.degel().await;
            parle.store(true, SeqCst);
            let mut fin = false;
            if mon_hote() {
                match &p {
                    Paquet::Ferme(r) => {
                        *verrou(&self.salon().mot) = Some(court(r));
                        fin = true;
                    }
                    Paquet::Attente => self.dire(REJOINT, Statut::Attend),
                    Paquet::Fiche(_) | Paquet::Adieu | Paquet::Releve(_) | Paquet::Campagne(_) => {}
                    // Le reste ne part que vers quelqu'un que l'hote a laisse entrer.
                    _ => admis.notify_one(),
                }
            }
            if hote != mon_hote() {
                hote = !hote;
                reste = droit(hote).0;
            }
            let (coup, par_s) = droit(hote);
            reste = (reste + vu.elapsed().as_secs_f64() * par_s).min(coup) - poids as f64;
            vu = Instant::now();
            self.apprendre(Nouvelle::Paquet(de, p)).await;
            if fin {
                return REFUSE;
            }
            if reste < 0.0 {
                sleep(Duration::from_secs_f64(-reste / par_s)).await;
            }
        }
    }

    /// Ce que notre code n'ecrit jamais : la liaison finit. Si c'est mon hote, mon joueur sait pourquoi.
    fn mal_parle(&self, mon_hote: bool, r: Refus) -> u32 {
        if mon_hote {
            verrou(&self.salon().mot).get_or_insert(r);
        }
        FAUTE
    }

    /// Le canal rapide va d'un invite a l'hote du moment, par la liaison qu'ils ont deja. L'hote change : il repart dans l'autre sens, ou ailleurs.
    async fn canal_rapide(self: &Arc<Self>, conn: &Connection, qui: JoueurId, admis: &Notify) -> u32 {
        let mut hote = self.salon().hote.subscribe();
        loop {
            let h = *hote.borrow_and_update();
            let sens = async {
                if h == self.moi() {
                    self.donner_sa_place(conn, qui).await
                } else if h == qui {
                    self.prendre_ma_place(conn, admis).await
                } else {
                    std::future::pending().await
                }
            };
            tokio::select! {
                r = sens => match r {
                    // Rate parce que l'hote vient de changer : ce n'est la faute de personne.
                    Some(raison) if self.hote_du_moment() == h => return raison,
                    _ => sleep(COURTE).await,
                },
                _ = hote.changed() => {}
            }
        }
    }

    // ---- les liaisons, des deux cotes ----

    /// La seance a dit au revoir, et ce qu'elle a ecrit est parti ; quatre secondes au plus.
    pub(super) async fn vider(&self) {
        let s = self.salon();
        for _ in 0..800 {
            if s.rangee.load(SeqCst) && verrou(&s.gens).is_empty() {
                return;
            }
            sleep(PAS).await;
        }
    }

    pub(super) async fn ouvrir_salon(&self, bout: &Endpoint) -> Result<(), String> {
        if !self.est_hote() {
            return Ok(());
        }
        let s = self.salon();
        *verrou(&s.adresse) = Some(mon_adresse(&s.route, bout).await?);
        self.donner_un_code(true).map_err(|r| r.texte)
    }

    /// Le code de la partie, pour les places libres. `ouvre` : elle s'ouvre avec lui.
    fn donner_un_code(&self, ouvre: bool) -> Result<(), Refus> {
        let s = self.salon();
        let adresse = verrou(&s.adresse).clone().filter(|_| self.est_hote())
            .ok_or_else(|| Refus::nouveau("invitation.hote", "Ce salon n'est pas ouvert ici."))?;
        let secret = verrou(&s.secret_d_avant).take().unwrap_or_else(hasard16);
        let numero = verrou(&s.porte).code_salon(secret, self.ms())?;
        let code = code::ecrire(&Invitation { adresse, secret });
        let ligne = ecrire_ligne("invitation", &json!({"k":"prete","numero":numero,"code":code,"salon":true,"places":s.places}));
        s.numero.store(numero, SeqCst);
        *verrou(&self.code) = code;
        if ouvre {
            self.dire(HOTE, Statut::Hote { joueurs: 1 });
        }
        // En dernier : le jeu qui la lit trouve la partie deja ouverte.
        if let Ok(l) = ligne {
            self.dire_au_jeu(l);
        }
        Ok(())
    }

    pub(super) async fn tenir_salon(self: Arc<Self>, bout: Endpoint) {
        let mon_adresse = async {
            let s = self.salon();
            if !self.est_hote() {
                // Pour le jour ou ce PC prendrait la suite.
                *verrou(&s.adresse) = mon_adresse(&s.route, &bout).await.ok();
            }
        };
        // Un relais cesse de lire qui lui en envoie trop : tout prend du retard sans que rien se perde. Il le dit une fois.
        // iroh compte depuis le lancement du jeu, une fois au plus par liaison au relais : une liaison neuve repart sans frein.
        let relais = async {
            let (mut liaisons, mut avant, mut vus) = (0, 0, 0);
            loop {
                let m = &bout.metrics().socket;
                let (faites, freinees) = (m.relay_conns_success.get(), m.relay_conns_ratelimited.get());
                if faites != liaisons {
                    (liaisons, avant) = (faites, vus);
                }
                vus = freinees;
                self.relais_freine.store(freinees.saturating_sub(avant).min(255) as u32, SeqCst);
                sleep(Duration::from_secs(1)).await;
            }
        };
        tokio::select! {
            _ = async { tokio::join!(self.clone().accueillir_au_salon(bout.clone()), self.clone().relier_tout(bout.clone()), mon_adresse) } => {}
            () = relais => {}
            () = self.clone().tenir_le_club(bout.clone()) => {}
        }
    }

    /// Une tache par joueur du carnet. Chez un invite, sans hote depuis trop longtemps, la partie est perdue.
    async fn relier_tout(self: Arc<Self>, bout: Endpoint) {
        let s = self.salon();
        let mut taches: BTreeMap<JoueurId, JoinHandle<()>> = BTreeMap::new();
        let (mut hote, mut la) = (self.hote_du_moment(), Instant::now());
        while !self.finie() {
            let h = self.hote_du_moment();
            if h != hote || self.est_hote() || self.relie_a(&h) {
                (hote, la) = (h, Instant::now());
            }
            let entre = s.entre.load(SeqCst);
            // Mon joueur peut continuer de son cote : qu'il ait le temps de choisir.
            let assez = match (entre, s.suite.load(SeqCst)) {
                (true, true) => Duration::from_secs(PATIENCE),
                (true, false) => RETOUR,
                (false, _) => REPRISE,
            };
            if la.elapsed() > assez {
                return self.fermer(if entre { Statut::Perdu } else { Statut::Introuvable });
            }
            let connus: Vec<_> = verrou(&s.carnet).keys().copied().collect();
            for qui in connus {
                if taches.get(&qui).is_none_or(JoinHandle::is_finished) {
                    taches.insert(qui, tokio::spawn(self.clone().garder(bout.clone(), qui)));
                }
            }
            sleep(Duration::from_millis(100)).await;
        }
    }

    /// Appelle ce joueur tant qu'il n'est pas relie. Un invite appelle l'hote aussitot ; entre invites, le plus petit commence. L'autre appelle
    /// aussi, un peu plus tard : des appels des deux cotes ouvrent mieux les pare-feu.
    async fn garder(self: Arc<Self>, bout: Endpoint, qui: JoueurId) {
        let s = self.salon();
        let (mut pause, mut seul) = (COURTE, Instant::now());
        // Combien d'essais depuis qu'on l'a perdu ; `None` : jamais vu encore.
        let mut essais: Option<usize> = None;
        while !self.finie() {
            self.degel().await;
            let Some(vers) = verrou(&s.carnet).get(&qui).cloned() else { return };
            let hote = self.hote_du_moment();
            let a_moi = qui == hote || (hote != s.moi && s.moi < qui);
            if self.relie_a(&qui) {
                (pause, seul, essais) = (COURTE, Instant::now(), Some(0));
            } else if a_moi || seul.elapsed() > APRES_LUI {
                let secret = if qui == s.premier { self.secret } else { [0; 16] };
                let delai = essais.map_or(POIGNEE, |n| RETROUVER[n % RETROUVER.len()]);
                essais = essais.map(|n| n + 1);
                match timeout(delai, frapper(&bout, &vers, &secret)).await {
                    // Il m'a appele entre temps.
                    Ok(Some((conn, ..))) if self.relie_a(&qui) => conn.close(COUPURE.into(), b"deja relie"),
                    Ok(Some((conn, envoi, lecture))) => {
                        self.vivre_avec(conn, envoi, lecture, qui, None, None).await;
                        (pause, seul, essais) = (COURTE, Instant::now(), Some(0));
                    }
                    _ if essais.is_some() && seul.elapsed() < PRESSE => {}
                    _ => pause = (pause * 2).min(Duration::from_secs(4)),
                }
            }
            sleep(pause).await;
        }
    }

    // ---- la porte ----

    async fn accueillir_au_salon(self: Arc<Self>, bout: Endpoint) {
        let s = self.salon();
        while let Some(entrant) = bout.accept().await {
            self.degel().await;
            let Some(entrant) = self.trier_le_club(entrant) else { continue };
            let de = match entrant.remote_addr() {
                IncomingAddr::Ip(a) if adresses::permise(s.route.chemin, a.ip()) => Reseau::from(a.ip()),
                IncomingAddr::Relay { .. } if s.route.chemin == Chemin::Relais => Reseau::Relais,
                // Il vient d'ailleurs que du chemin choisi : pas meme une reponse.
                _ => {
                    entrant.ignore();
                    continue;
                }
            };
            if verrou(&s.porte).chargee() && !entrant.remote_addr_validated() {
                let _ = entrant.retry();
            } else if !self.finie() && verrou(&s.porte).arriver(de, self.ms()) {
                let tour = Tour(self.clone(), de);
                tokio::spawn(self.clone().recevoir_quelqu_un(entrant, tour));
            } else {
                entrant.refuse();
            }
        }
    }

    async fn recevoir_quelqu_un(self: Arc<Self>, entrant: Incoming, tour: Tour) {
        let Ok(Some((conn, envoi, lecture, salut))) = timeout(POIGNEE, salut_recu(entrant)).await else { return };
        let s = self.salon();
        // Prouve par la liaison : jamais ce qu'un message pretend.
        let qui = JoueurId(*conn.remote_id().as_bytes());
        let invitation = match salut.verifier() {
            _ if qui == s.moi => Err(Refus::nouveau("hote.moi", "C'est ta propre partie.")),
            Err(refus) => {
                // Un inconnu, sans le bon code, ne fait rien ecrire chez l'hote.
                if self.est_hote() && verrou(&s.porte).frapper(&qui, &salut.secret, self.ms()).is_ok() {
                    self.dire_l_autre_version();
                }
                Err(refus)
            }
            Ok(secret) => {
                let porte = verrou(&s.porte);
                if self.est_hote() || porte.connait(&qui) {
                    porte.frapper(&qui, &secret, self.ms())
                } else {
                    Err(Refus::nouveau("hote.change", "L'hôte de cette partie a changé : demande-lui son nouveau code."))
                }
            }
        };
        match invitation {
            Ok(i) => self.vivre_avec(conn, envoi, lecture, qui, i, Some(tour)).await,
            Err(refus) => dire_non(conn, envoi, refus).await,
        }
    }

    /// Un ami a frappe avec un autre HNH que le mien : mon joueur sait quoi lui dire, sans son nom.
    pub(crate) fn dire_l_autre_version(&self) {
        let ms = self.ms();
        let mut dit = verrou(&self.salon().autre_version);
        if dit.is_none_or(|t| ms >= t + REDIRE_VERSION_MS) {
            *dit = Some(ms);
            let texte = "Un ami n'a pas pu entrer : son HNH n'a pas la même version que le tien. Mettez vos deux launchers à jour.";
            self.dire_au_jeu(ecrire_ligne("annonce", &json!({"k": "ami.version", "texte": texte})).unwrap_or_default());
        }
    }

    /// Un visiteur muet ne garde pas la porte ; un hote absent ne fait pas attendre sans fin. Admis : son tour est rendu.
    async fn patienter(&self, tour: Option<Tour>, qui: JoueurId, parle: &AtomicBool) -> u32 {
        // Celui que j'ai appele, ou un autre invite : pas de porte entre nous.
        let Some(tour) = tour.filter(|_| self.est_hote()) else { return std::future::pending().await };
        for s in 0..PATIENCE {
            if self.place_de(&qui).is_some() {
                drop(tour);
                return std::future::pending().await;
            }
            if s >= PREMIER_MOT && !parle.load(SeqCst) {
                return REFUSE;
            }
            sleep(Duration::from_secs(1)).await;
        }
        self.renvoyer(&qui, Refus::nouveau("hote.muet", "L'hôte n'a pas répondu. Réessaie quand il est devant son écran."));
        std::future::pending().await
    }

    fn place_de(&self, qui: &JoueurId) -> Option<usize> {
        verrou(&self.salon().gens).get(qui).and_then(|l| l.place)
    }

    // ---- le canal rapide : rend pourquoi couper la liaison, ou rien s'il a seulement fini ----

    /// Chez l'hote : le second flux. Il vit dans sa propre tache : elle finit toujours par rendre sa place.
    async fn donner_sa_place(self: &Arc<Self>, conn: &Connection, qui: JoueurId) -> Option<u32> {
        let Ok((envoi, lecture)) = conn.accept_bi().await else { return Some(COUPURE) };
        // Sa place est posee juste avant que `Admis` parte ; il n'y a jamais longtemps a attendre.
        let place = async {
            loop {
                match self.place_de(&qui) {
                    Some(p) => return p,
                    None => sleep(PAS).await,
                }
            }
        };
        let Ok(place) = timeout(Duration::from_secs(2), place).await else { return Some(FAUTE) };
        let Ok(Some((conn, envoi, lecture, place, generation))) = timeout(POIGNEE, self.saluer(conn.clone(), envoi, lecture, Some(place))).await else {
            return Some(FAUTE);
        };
        // Un tir n'attend pas derriere un gros etat.
        let _ = envoi.set_priority(1);
        let moi = self.clone();
        let _ = tokio::spawn(async move { moi.tenir(conn, envoi, lecture, place, generation).await }).await;
        None
    }

    async fn prendre_ma_place(self: &Arc<Self>, conn: &Connection, admis: &Notify) -> Option<u32> {
        admis.notified().await;
        let Ok(Ok((conn, envoi, lecture, generation))) = timeout(POIGNEE, self.saluer_l_hote(conn.clone())).await else { return Some(COUPURE) };
        let _ = envoi.set_priority(1);
        self.salon().entre.store(true, SeqCst);
        self.dire(DEDANS, Statut::Dedans { place: 0, joueurs: 0 });
        let moi = self.clone();
        let _ = tokio::spawn(async move { moi.tenir(conn, envoi, lecture, 0, generation).await }).await;
        None
    }
}

/// Un texte venu d'un autre PC : court, et sans caractere cache.
fn net(t: &str, n: usize) -> String {
    t.chars().filter(|c| !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')).take(n).collect()
}

pub fn court(r: &Refus) -> Refus {
    let code: String = r.code.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')).take(40).collect();
    Refus { code: if code.is_empty() { "autre".into() } else { code }, texte: net(&r.texte, 240) }
}

/// Le premier mot d'un visiteur.
struct Salut {
    /// Son edition, puis son canal rapide ; rien : ce n'est pas un HNH.
    sien: Option<(u32, u32)>,
    secret: [u8; 16],
}

impl Salut {
    fn lire(b: &[u8; SALUT]) -> Self {
        let nombre = |i: usize| u32::from_le_bytes(std::array::from_fn(|k| b[i + k]));
        Self { sien: (&b[..4] == MAGIE).then(|| (nombre(4), nombre(8))), secret: std::array::from_fn(|k| b[12 + k]) }
    }
    /// Deux HNH differents ne jouent pas ensemble. C'est l'autre joueur qui lit ces mots : `toi`, c'est lui.
    fn verifier(&self) -> Result<[u8; 16], Refus> {
        let texte = match self.sien {
            Some(s) if s == (EDITION, VERSION) => return Ok(self.secret),
            Some(s) if s < (EDITION, VERSION) => "Ton HNH est plus ancien que celui de l'hôte. Mets ton launcher à jour, puis réessaie.",
            Some(_) => "Le HNH de l'hôte est plus ancien que le tien. Demande-lui de mettre son launcher à jour, puis réessaie.",
            None => "Vos deux HNH n'ont pas la même version. Mettez vos deux launchers à jour, puis réessayez.",
        };
        Err(Refus::nouveau("version", texte))
    }
}

/// `None` : la liaison n'a rien donne.
async fn salut_recu(entrant: Incoming) -> Option<(Connection, SendStream, RecvStream, Salut)> {
    let conn = entrant.accept().ok()?.await.ok()?;
    let (envoi, mut lecture) = conn.accept_bi().await.ok()?;
    let mut b = [0u8; SALUT];
    lecture.read_exact(&mut b).await.ok()?;
    Some((conn, envoi, lecture, Salut::lire(&b)))
}

fn entete() -> [u8; 12] {
    let mut b = [0; 12];
    b[..4].copy_from_slice(MAGIE);
    b[4..8].copy_from_slice(&EDITION.to_le_bytes());
    b[8..].copy_from_slice(&VERSION.to_le_bytes());
    b
}

async fn frapper(bout: &Endpoint, vers: &EndpointAddr, secret: &[u8; 16]) -> Option<(Connection, SendStream, RecvStream)> {
    let conn = appeler(bout, vers, ALPN).await?;
    let (mut envoi, lecture) = conn.open_bi().await.ok()?;
    envoi.write_all(&[&entete()[..], secret].concat()).await.ok()?;
    Some((conn, envoi, lecture))
}

/// Non, avec la raison, avant toute inscription.
async fn dire_non(conn: Connection, mut envoi: SendStream, refus: Refus) {
    if let Ok(o) = paquets::ecrire(&Paquet::Ferme(refus)) {
        let _ = timeout(Duration::from_secs(1), async {
            let _ = envoi.write_all(&o).await;
            let _ = envoi.finish();
            let _ = envoi.stopped().await;
        })
        .await;
    }
    conn.close(REFUSE.into(), b"");
}

/// Lit la fiche d'une partie et repart, sans entrer ni frapper, avec une cle d'un instant : l'hote n'apprend pas qui regarde, et ne montre
/// que ce qu'il dit a tout le monde. Bloque dix secondes au plus : a appeler hors du fil de la fenetre.
pub fn fiche(texte: &str, route: &Route) -> Result<FicheSession, Refus> {
    fiche_avec(texte, route, SecretKey::generate())
}

/// Pareil, sous la cle de ce PC : un membre de la campagne voit tout. Une cle n'a qu'une liaison : jamais pendant qu'on joue chez cet hote.
pub fn fiche_avec(texte: &str, route: &Route, cle: SecretKey) -> Result<FicheSession, Refus> {
    let i = code::lire(texte).ok_or_else(code_faux)?;
    route.verifier(&i.adresse)?;
    let panne = |e: String| Refus::nouveau("panne", format!("Le réseau ne s'est pas ouvert : {e}"));
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| panne(e.to_string()))?;
    let lue = rt.block_on(async {
        let bout = timeout(Duration::from_secs(5), ouvrir_bout(route, cle, Vec::new(), 2)).await;
        let bout = bout.map_err(|_| panne("ouverture trop longue".into()))?.map_err(panne)?;
        let lue = timeout(Duration::from_secs(8), demander_la_fiche(&bout, &i)).await;
        let _ = timeout(Duration::from_secs(1), bout.close()).await;
        lue.unwrap_or_else(|_| Err(Refus::nouveau("hote.absent", "Je ne trouve pas l'hôte. Vérifie que sa partie est ouverte.")))
    });
    rt.shutdown_timeout(Duration::from_secs(1));
    lue
}

async fn demander_la_fiche(bout: &Endpoint, i: &Invitation) -> Result<FicheSession, Refus> {
    let perdu = || Refus::nouveau("hote.perdu", "L'hôte n'a pas répondu jusqu'au bout. Réessaie.");
    let absent = || Refus::nouveau("hote.absent", "Je ne trouve pas l'hôte. Vérifie que sa partie est ouverte.");
    let (conn, mut envoi, mut lecture) = frapper(bout, &i.adresse, &i.secret).await.ok_or_else(absent)?;
    // L'hote a pu dire non des le premier mot : l'ecriture echoue alors, la raison se lit quand meme.
    let _ = envoi.write_all(&paquets::ecrire(&Paquet::Fiche(None))?).await;
    loop {
        match paquets::lire(&mut lecture, || false).await? {
            Some((Paquet::Fiche(Some(f)), _)) => {
                conn.close(FIN.into(), b"");
                // Ces textes viennent d'un autre PC, et finissent a l'ecran.
                let mut f = *f;
                (f.nom, f.hote) = (nom_propre(&f.nom)?, nom_propre(&f.hote)?);
                if let Some(c) = &mut f.campagne {
                    (c.nom, c.point) = (net(&c.nom, 60), net(&c.point, 80));
                    c.membres.truncate(32);
                    c.membres.iter_mut().for_each(|m| *m = net(m, 24));
                }
                let x = &mut f.exigences;
                (x.jeu, x.hnh) = (net(&x.jeu, 40), net(&x.hnh, 40));
                x.mods.iter_mut().for_each(|m| (m.id, m.nom) = (net(&m.id, 80), net(&m.nom, 60)));
                return Ok(f);
            }
            Some((Paquet::Ferme(r), _)) => return Err(court(&r)),
            Some(_) => {}
            None => return Err(perdu()),
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Une adresse dite par l'hote ne fait jamais sortir ce PC du chemin que son joueur a choisi.
    #[test]
    fn le_carnet_reste_sur_le_chemin_choisi() {
        let seance = |p: &Arc<Partie>, _: mpsc::Receiver<Nouvelle>| {
            while !p.finie() {
                std::thread::sleep(PAS);
            }
            Ok(())
        };
        let local = Reglages { local: true, perte: 0, retard_ms: 0, silence_ms: 0 };
        let p = Partie::avec_seance(local, Cote::Hote { places: 4, bloques: Vec::new(), suite: None }, Route::default(), SecretKey::generate(), seance).unwrap();
        let (qui, ici) = (crate::identite::joueur(&SecretKey::generate()), Some("127.0.0.1:5".parse().unwrap()));
        let connus = || verrou(&p.salon().carnet).len();
        for ou in [None, Some("192.0.2.1:5"), Some("192.168.1.5:5"), Some("[2001:db8::1]:5"), Some("127.0.0.1:0")] {
            p.noter(qui, ou.map(|a| a.parse().unwrap()));
            assert_eq!(connus(), 0, "{ou:?}");
        }
        p.noter(p.moi(), ici);
        assert_eq!(connus(), 0, "moi");
        p.noter(qui, ici);
        assert_eq!(connus(), 1);
        p.connaitre(&[], false);
        assert_eq!(connus(), 0, "plus de la partie");
        p.quitter();
    }

    /// Je tiens la partie. Celui qui me lit hote trouve toujours un code a donner ; et le fil du reseau, qui apprend apres coup que la liaison avec
    /// l'ancien hote est finie, ne m'affiche pas « Reconnexion » pour toujours.
    #[test]
    fn le_nouvel_hote_a_son_code_et_le_reste() {
        let seance = |p: &Arc<Partie>, _: mpsc::Receiver<Nouvelle>| {
            while !p.finie() {
                std::thread::sleep(PAS);
            }
            Ok(())
        };
        let local = Reglages { local: true, perte: 0, retard_ms: 0, silence_ms: 0 };
        let p = Partie::avec_seance(local, Cote::Hote { places: 4, bloques: Vec::new(), suite: None }, Route::default(), SecretKey::generate(), seance).unwrap();
        let t = Instant::now();
        while p.phase() != HOTE {
            assert!(t.elapsed() < Duration::from_secs(10), "{:?}", p.statut());
            std::thread::sleep(PAS);
        }
        let autre = crate::identite::joueur(&SecretKey::generate());
        for tour in 0..400 {
            p.changer_d_hote(autre, 1);
            assert_ne!(p.phase(), HOTE);
            let pret = AtomicBool::new(false);
            let lu = std::thread::scope(|s| {
                let lecteur = s.spawn(|| {
                    pret.store(true, SeqCst);
                    while p.phase() != HOTE {
                        std::hint::spin_loop();
                    }
                    p.code()
                });
                while !pret.load(SeqCst) {
                    std::hint::spin_loop();
                }
                p.changer_d_hote(p.moi(), 0);
                lecteur.join().unwrap()
            });
            assert!(!lu.is_empty(), "tour {tour} : hote, et pas de code a donner");
        }
        p.sans_hote(COUPURE);
        assert_eq!(p.phase(), HOTE, "{:?}", p.statut());
        p.quitter();
    }

    /// La seance a pris le dernier mot de l'hote, et ne l'a pas encore traite : la file est vide, et rien n'est fini pour autant.
    #[test]
    fn un_mot_pris_n_est_pas_encore_lu() {
        let autre = crate::identite::joueur(&SecretKey::generate());
        let seance = move |p: &Arc<Partie>, mut nouvelles: mpsc::Receiver<Nouvelle>| {
            while !p.finie() {
                if let Some(Nouvelle::Demande(..)) = p.prendre(&mut nouvelles) {
                    std::thread::sleep(Duration::from_millis(300));
                    p.changer_d_hote(autre, 1);
                }
                std::thread::sleep(PAS);
            }
            Ok(())
        };
        let local = Reglages { local: true, perte: 0, retard_ms: 0, silence_ms: 0 };
        let p = Partie::avec_seance(local, Cote::Hote { places: 4, bloques: Vec::new(), suite: None }, Route::default(), SecretKey::generate(), seance).unwrap();
        let file = &p.salon().nouvelles;
        assert!(file.try_send(Nouvelle::Demande("la suite".into(), json!({}))).is_ok());
        while file.capacity() < file.max_capacity() {
            std::thread::sleep(PAS);
        }
        let mon_hote = || p.hote_du_moment() == p.moi();
        assert!(mon_hote(), "la file est vide, et il ne sait encore rien");
        let attente = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        assert!(!attente.block_on(p.tout_est_lu(mon_hote)), "il a conclu avant d'avoir lu");
        p.quitter();
    }
}
