// SPDX-License-Identifier: GPL-3.0-or-later
//! Le fil du HNH Club : une question, une réponse, entre deux amis, par le relais que le joueur a accepté. Chacun parle depuis la prise de
//! son identité : le relais ne remet rien à une autre clé, et la liaison prouve qui répond. Un inconnu n'a pas de réponse du tout : pour lui,
//! ce PC est éteint.
use super::*;
use crate::club::cahier::Suite;
use crate::club::{Club, Ligne};
use iroh::Watcher;
use iroh::endpoint::VarInt;

pub(crate) const ALPN: &[u8] = b"hnh/club/1";
/// Un mot du Club : quelques nombres, un nom et parfois un code.
const MOT_MAX: usize = 2048;
/// Le temps donné à un ami qui frappe.
const SERVIR: Duration = Duration::from_millis(4_500);
/// Ce que ce PC demande à la fois ; les autres amis attendent leur tour.
const A_LA_FOIS: usize = 12;
const REGARDER: Duration = Duration::from_millis(250);

/// `http://127.0.0.1:PORT/` : le relais imité des essais, sur ce PC.
pub(super) fn relais_d_ici(r: &str) -> bool {
    r.strip_prefix("http://127.0.0.1:").is_some_and(|p| p.trim_end_matches('/').parse::<u16>().is_ok())
}

/// Le Club et la partie : jamais avant qu'elle vive, jamais après.
#[derive(Default)]
pub(crate) enum Suivi {
    #[default]
    Personne,
    Par(Arc<Club>, #[allow(dead_code)] Ligne),
    Fini,
}

impl Route {
    pub(crate) fn par_relais(&self) -> bool {
        self.chemin == Chemin::Relais
    }
}

fn adresse(route: &Route, qui: &JoueurId) -> Option<EndpointAddr> {
    Some(EndpointAddr::new(EndpointId::from_bytes(&qui.0).ok()?).with_relay_url(route.relais.clone()?))
}

/// Rien : absent, ou il n'est pas mon ami. Les deux se ressemblent exprès.
async fn demander(bout: &Endpoint, vers: &EndpointAddr, mot: &[u8]) -> Option<Vec<u8>> {
    let conn = appeler(bout, vers, ALPN).await?;
    let (mut envoi, mut lecture) = conn.open_bi().await.ok()?;
    envoi.write_all(mot).await.ok()?;
    envoi.finish().ok()?;
    let reponse = lecture.read_to_end(MOT_MAX).await.ok();
    conn.close(VarInt::from_u32(FIN), b"");
    reponse
}

/// Ce visiteur vient-il pour le Club ? Lu dans son premier paquet, sans lui répondre.
fn pour_le_club(entrant: &Incoming) -> bool {
    entrant.decrypt().and_then(|p| p.alpns()).is_some_and(|l| l.flatten().any(|a| a == ALPN))
}

/// Un ami, ou personne. Le relais dit qui frappe avant toute réponse ; la liaison le prouve ensuite.
fn accueillir(club: &Arc<Club>, entrant: Incoming) {
    let IncomingAddr::Relay { endpoint_id, .. } = entrant.remote_addr() else { return entrant.ignore() };
    let qui = JoueurId(*endpoint_id.as_bytes());
    if !club.frappe(&qui) {
        return entrant.ignore();
    }
    let club = club.clone();
    tokio::spawn(timeout(SERVIR, async move {
        let conn = entrant.accept().ok()?.await.ok()?;
        if conn.remote_id() != endpoint_id {
            return None;
        }
        let (mut envoi, mut lecture) = conn.accept_bi().await.ok()?;
        let mot = lecture.read_to_end(MOT_MAX).await.ok()?;
        let reponse = club.recu(&qui, &mot)?;
        envoi.write_all(&reponse).await.ok()?;
        envoi.finish().ok()?;
        conn.closed().await;
        Some(())
    }));
}

/// Les questions de ce PC, tant que cette prise vit. Chacune dans sa tâche : un ami lent n'en retarde pas un autre.
async fn questionner(club: Arc<Club>, bout: Endpoint, route: Route) {
    let (place, mut relais) = (Arc::new(tokio::sync::Semaphore::new(A_LA_FOIS)), bout.home_relay_status());
    loop {
        // Sans relais, une question dirait « absent » de tout le monde.
        club.en_ligne(relais.get().iter().any(|r| r.is_connected()));
        for (qui, mot, suite) in club.a_dire(place.available_permits()) {
            let Ok(tour) = place.clone().try_acquire_owned() else { break };
            let (club, bout, vers) = (club.clone(), bout.clone(), adresse(&route, &qui));
            tokio::spawn(async move {
                let reponse = match vers {
                    Some(v) => timeout(suite.delai(), demander(&bout, &v, &mot)).await.ok().flatten(),
                    None => None,
                };
                drop(tour);
                club.reponse(&qui, suite, reponse.as_deref());
            });
        }
        if let Some(adieux) = club.adieux_dus() {
            dire_adieu(&bout, &route, adieux).await;
        }
        let _ = timeout(REGARDER, club.reveil.notified()).await;
    }
}

/// Les amis présents l'apprennent tout de suite, au lieu d'attendre une question sans réponse.
async fn dire_adieu(bout: &Endpoint, route: &Route, adieux: Vec<(JoueurId, Vec<u8>)>) {
    let partis: Vec<_> = adieux.into_iter().filter_map(|(qui, mot)| {
        let (bout, vers) = (bout.clone(), adresse(route, &qui)?);
        Some(tokio::spawn(timeout(Suite::Rien.delai(), async move { drop(demander(&bout, &vers, &mot).await) })))
    }).collect();
    let _ = timeout(Duration::from_millis(1_500), async {
        for p in partis {
            let _ = p.await;
        }
    })
    .await;
}

/// Le launcher : une prise à lui, tant que le jeu ne tient pas la ligne. Rend la main quand `encore` est faux.
pub(crate) async fn tenir(club: &Arc<Club>, route: &Route, cle: &SecretKey, encore: impl Fn() -> bool) -> Result<(), String> {
    let bout = timeout(Duration::from_secs(8), ouvrir_bout(route, cle.clone(), vec![ALPN.to_vec()], 2)).await.map_err(|_| "ouverture trop longue")??;
    let fin = async {
        while encore() {
            sleep(Duration::from_millis(100)).await;
        }
    };
    let portier = async {
        while let Some(entrant) = bout.accept().await {
            accueillir(club, entrant);
        }
    };
    tokio::select! {
        () = fin => {}
        () = portier => {}
        () = questionner(club.clone(), bout.clone(), route.clone()) => {}
    }
    if club.dit_adieu() {
        dire_adieu(&bout, route, club.adieux()).await;
    }
    let _ = timeout(Duration::from_millis(500), bout.close()).await;
    Ok(())
}

impl Partie {
    /// Le Club de ce PC suit cette partie : la même prise sert aux deux, car le relais ne remet les paquets qu'à la plus neuve.
    pub(crate) fn suivre_le_club(&self, club: Arc<Club>) {
        let ligne = club.prendre_la_ligne();
        let mut ici = verrou(&self.salon().club);
        // Le réseau est déjà fermé : la ligne revient au launcher (`ligne` tombe ici).
        if !matches!(*ici, Suivi::Fini) {
            *ici = Suivi::Par(club, ligne);
        }
    }
    /// Le réseau de cette partie est fermé, quoi qu'il soit arrivé.
    pub(in crate::reseau) fn rendre_le_club(&self) {
        if let Some(s) = &self.salon {
            let fini = std::mem::replace(&mut *verrou(&s.club), Suivi::Fini);
            drop(fini);
        }
    }
    pub(crate) fn le_club(&self) -> Option<Arc<Club>> {
        match &*verrou(&self.salon.as_ref()?.club) {
            Suivi::Par(c, _) => Some(c.clone()),
            _ => None,
        }
    }
    /// Rien : c'était pour le Club, il s'en occupe.
    pub(super) fn trier_le_club(&self, entrant: Incoming) -> Option<Incoming> {
        if !pour_le_club(&entrant) {
            return Some(entrant);
        }
        match self.le_club() {
            Some(c) => accueillir(&c, entrant),
            None => entrant.ignore(),
        }
        None
    }
    pub(super) async fn tenir_le_club(self: Arc<Self>, bout: Endpoint) {
        let club = loop {
            match self.le_club() {
                Some(c) => break c,
                None => sleep(REGARDER).await,
            }
        };
        questionner(club, bout, self.salon().route.clone()).await;
    }
}
