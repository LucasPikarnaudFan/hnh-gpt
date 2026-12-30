// SPDX-License-Identifier: GPL-3.0-or-later
//! En face d'une vraie session d'hote, X : un joueur que l'hote a laisse entrer, et dont le programme est modifie. Ce sont les preuves de la
//! relecture de la liaison, retournees : G1 (la main), G2 (la pause), M1 (la memoire), M2 (le mandat), M3 (le disque).
mod commun;
use commun::*;
use hnh_contrat::*;
use hnh_session::{Session, Sortie};
use serde_json::{Value, json};

const X: usize = 1;
const AMI: usize = 2;

/// « J'ai perdu l'hote, et voici ma voix. »
fn perdu(mandat: u64, pour: usize) -> Paquet {
    let session = fiche(4).session;
    Paquet::Releve(json!({"k": "perdu", "session": session, "epoque": 0, "seq": 0, "rev": 0, "vus": 0, "apte": true, "mandat": mandat, "pour": jid(pour)}))
}

/// « L'hote, c'est lui. »
fn ici(epoque: u64, hote: usize, tient: bool) -> Paquet {
    Paquet::Releve(json!({"k": "ici", "session": fiche(4).session, "epoque": epoque, "hote": jid(hote), "tient": tient}))
}

struct Hote {
    s: Session,
    ms: u64,
    vu: Vec<Sortie>,
    demandes: u128,
}

impl Hote {
    /// Ceux-la frappent, et l'hote dit oui.
    fn avec(releve: bool, role: Role, joueurs: &[usize]) -> Self {
        let mut s = Session::heberger(jid(0), "Hote", fiche(4), registre(false, false), 1000).unwrap();
        s.releve_automatique(releve);
        let mut h = Self { s, ms: 1000, vu: Vec::new(), demandes: 0 };
        for i in joueurs { h.entrer(*i, role); }
        h.avancer(1000);
        assert_eq!(h.s.participants().len(), 1 + joueurs.len());
        h
    }
    fn entrer(&mut self, i: usize, role: Role) {
        let l = self.s.relie(jid(i), self.ms);
        self.vu.extend(l);
        self.recoit(i, Paquet::Entree(entree(i)));
        let l = self.s.repondre_a(jid(i), true, role, self.ms);
        self.vu.extend(l);
    }
    /// Comme sur le fil : ecrit, puis relu.
    fn recoit(&mut self, de: usize, p: Paquet) {
        let p = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        let l = self.s.recevoir(jid(de), p, self.ms);
        self.vu.extend(l);
    }
    fn avancer(&mut self, duree: u64) {
        for _ in 0..duree / 100 {
            self.ms += 100;
            let l = self.s.battre(self.ms);
            self.vu.extend(l);
        }
    }
    fn mandat(&self) -> u64 { self.s.registre().epoque() >> 32 }
    fn dit(&self, quoi: &str) -> bool { self.vu.iter().any(|x| matches!(x, Sortie::Annonce { code, .. } if code == quoi)) }
    fn exclure(&mut self, i: usize) {
        let l = self.s.exclure(jid(i), "triche", self.ms);
        self.vu.extend(l);
    }
    /// Le joueur de l'hote prend cet objet : vrai s'il l'a aussitot.
    fn joue(&mut self, objet: u64) -> bool {
        let (id, l) = self.s.demander("objets", json!({"k": "prendre", "n": objet}), self.ms);
        let fait = l.iter().any(|x| matches!(x, Sortie::Reponse(Reponse::Accepte { id: k, .. }) if *k == id));
        self.vu.extend(l);
        fait
    }
    fn demande(&mut self, de: usize, quoi: Value) -> Id {
        self.demandes += 1;
        let id = Id(self.demandes.to_le_bytes());
        self.recoit(de, Paquet::Intention(Intention { id, module: "objets".into(), quoi }));
        id
    }
    /// Combien de ces demandes ont ete refusees avec ce code ?
    fn refusees(&self, ids: &[Id], quoi: &str) -> usize {
        let refus = |id: &Id| self.vu.iter().any(|x| matches!(x, Sortie::Envoyer { paquet: Paquet::Reponse(Reponse::Refuse { id: k, refus }), .. } if k == id && refus.code == quoi));
        ids.iter().filter(|id| refus(id)).count()
    }
    /// La main passe a l'ami, qui dit oui puis se tait : cinq secondes ou rien ne se juge.
    fn geler(&mut self) {
        let l = self.s.ceder(Some(jid(AMI)), self.ms);
        self.vu.extend(l);
        self.recoit(AMI, Paquet::Releve(json!({"k": "veut", "refus": null})));
    }
}

/// G1. Ni la voix qu'il se donne, ni l'hote qu'il dit etre, ni un etat fabrique : l'hote garde la main et joue sans une pause, puis le fait sortir.
#[test]
fn x_ne_prend_pas_la_main() {
    for (releve, role) in [(false, Role::Invite), (false, Role::Membre), (true, Role::Invite), (true, Role::Membre)] {
        let mut h = Hote::avec(releve, role, &[X]);
        for n in 0..40 {
            let mandat = h.mandat() + 1 + n % 3;
            h.recoit(X, perdu(mandat, X));
            h.recoit(X, ici((mandat << 32) | 1, X, n % 2 == 0));
            let mut etat = h.s.registre().instantane();
            (etat.epoque, etat.seq) = ((mandat << 32) | 1, etat.seq + 1);
            etat.modules.get_mut("bourse").unwrap().etat = json!([999_999, [], 0]);
            let un = |i: usize, place, role| Participant { id: jid(i), place, nom: format!("Joueur{i}"), role, present: true };
            let participants = vec![un(X, 0, Role::Proprietaire), un(0, 1, Role::Invite)];
            h.recoit(X, Paquet::Etat(Box::new(etat.clone())));
            h.recoit(X, Paquet::Admis { place: 1, participants, etat: Box::new(etat) });
            h.avancer(700);
            assert_eq!(h.s.hote(), jid(0), "releve {releve}, mot {n}");
            assert!(h.joue(100 + n), "releve {releve}, mot {n} : l'hote joue toujours");
        }
        assert_eq!(h.s.registre().module("bourse").unwrap().instantane()[0], 400);
        assert!(!h.dit("pause") && !h.dit("releve.faite"), "releve {releve}");
        h.exclure(X);
        assert_eq!(h.s.participants().len(), 1);
    }
}

/// G1, a quatre, trente millisecondes de trajet, les invites relies au seul hote : deux mots d'un membre ne changent rien.
#[test]
fn a_quatre_deux_mots_d_un_membre_ne_changent_rien() {
    for releve in [false, true] {
        let mut m = if releve { Monde::releve(4) } else { Monde::en_etoile(4, Role::Membre) };
        for (i, j) in [(1, 2), (1, 3), (2, 3)] { m.couper(i, j); }
        m.latence = 30;
        let mandat = m.s(0).registre().epoque() >> 32;
        for plus in [1, 3] { m.poser(3, 0, Some(ici(((mandat + plus) << 32) | 1, 3, false))); }
        m.avancer(60_000);
        let id = m.prendre(1, 5);
        m.avancer(1000);
        assert!(m.hotes() == [0] && m.acceptee(1, id), "releve {releve} : {}", m.decrire());
        m.latence = 0;
        m.avancer(500);
        m.d_accord(&[0, 1, 2, 3]);
    }
}

/// G2. Un mot de X puis le silence, et un ami coupe avec lui : d'office l'hote ne s'arrete pas une seconde. Un autre ami entre, et X sort.
#[test]
fn personne_ne_met_l_hote_en_pause() {
    let mut h = Hote::avec(false, Role::Membre, &[X, AMI]);
    h.recoit(X, perdu(h.mandat() + 1, X));
    let l = h.s.delie(jid(AMI), h.ms);
    h.vu.extend(l);
    for n in 0..60 {
        h.avancer(1000);
        assert!(h.joue(n), "seconde {n}");
    }
    h.exclure(X);
    h.entrer(3, Role::Membre);
    h.avancer(500);
    assert_eq!(h.s.participants().iter().map(|p| p.id).collect::<Vec<_>>(), [jid(0), jid(3)]);
    assert!(h.joue(100) && !h.dit("pause"));
}

/// M1. Pendant que la main passe, ce que X demande est garde, mais trente-deux demandes et 32 Kio au plus ; le reste est refuse avec un mot clair.
#[test]
fn les_demandes_gardees_sont_bornees() {
    let mut h = Hote::avec(false, Role::Membre, &[X, AMI]);
    h.geler();
    assert!(!h.joue(1), "la main passe : rien ne se juge");
    let lourde = h.demande(X, json!(vec![json!({"": 0}); 37_000]));
    assert_eq!(h.refusees(&[lourde], "intention.lourde"), 1);
    let petites: Vec<_> = (0..40).map(|n| h.demande(X, json!({"k": "prendre", "n": 100 + n}))).collect();
    assert_eq!(h.refusees(&petites, "intention.attente"), 40 - 32);
    h.avancer(6000);
    assert!(h.dit("releve.gardee"), "l'ami n'a rien prouve : l'hote garde la partie");
    let pris = |h: &Hote| h.s.registre().module("objets").unwrap().instantane().as_array().unwrap().len();
    assert_eq!(pris(&h), 33, "les trente-deux gardees, et celle de l'hote");
    h.geler();
    let grosses: Vec<_> = (0..20).map(|n| h.demande(X, json!({"k": "prendre", "n": 200 + n, "mot": "x".repeat(3900)}))).collect();
    assert_eq!(h.refusees(&grosses, "intention.attente"), 20 - 8, "32 Kio par joueur");
    h.avancer(6000);
    assert_eq!(pris(&h), 33 + 8);
}

/// M2. Le mandat ne monte pas parce que X le dit ; releve automatique allumee, il monte peu et reste lisible par tous.
#[test]
fn le_mandat_ne_gonfle_pas() {
    for releve in [false, true] {
        let mut h = Hote::avec(releve, Role::Membre, &[X]);
        let avant = h.mandat();
        for n in 0..2000 {
            let haut = h.mandat() + [1, 64, 65, 4096, 1 << 40][n % 5];
            h.recoit(X, perdu(haut, X));
            h.recoit(X, ici((haut.min(1 << 30) << 32) | 1, X, false));
            h.avancer(200);
        }
        assert!(if releve { h.mandat() < (1 << 20) } else { h.mandat() == avant }, "releve {releve} : {}", h.mandat());
        assert!(h.joue(1) && h.s.hote() == jid(0));
    }
}

/// M3. Une rafale de demandes qui valent chacune un point de reprise n'ecrit qu'un point toutes les dix secondes, et le dernier a tout.
#[test]
fn une_rafale_n_ecrit_pas_sans_fin() {
    let mut h = Hote::avec(false, Role::Membre, &[X]);
    for n in 0..600 {
        h.demande(X, json!({"k": "prendre", "n": 10 * n}));
        h.avancer(100);
    }
    h.avancer(11_000);
    let points: Vec<_> = h.vu.iter().filter_map(|x| if let Sortie::Enregistrer { etat, .. } = x { Some(etat.seq) } else { None }).collect();
    assert!((6..=8).contains(&points.len()), "{points:?}");
    assert_eq!(points.last().copied(), Some(h.s.registre().seq()));
}

/// X dit a un autre invite que l'hote a change. Dedans, il n'ecoute pas ; hote perdu, il n'y va pas non plus, et son joueur est prevenu une fois.
#[test]
fn un_invite_n_en_croit_que_son_hote() {
    let mut m = Monde::avec(3, Role::Membre);
    let epoque = ((m.s(0).registre().epoque() >> 32) + 1) << 32;
    m.poser(X, AMI, Some(ici(epoque, X, true)));
    let id = m.prendre(AMI, 1);
    m.avancer(1000);
    assert!(m.s(AMI).hote() == jid(0) && m.acceptee(AMI, id) && !m.dit(AMI, "hote.ailleurs"));
    m.tuer(0);
    for _ in 0..5 {
        m.poser(X, AMI, Some(ici(epoque, X, true)));
        m.avancer(5000);
    }
    assert!(m.s(AMI).hote() == jid(0) && m.annonces(AMI, "hote.ailleurs").len() == 1, "{}", m.decrire());
}
