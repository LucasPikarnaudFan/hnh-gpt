//! HNH, 29 déc. 2026 : une ligne courte par image (`LARP_HNH_LONGUES_IMAGES=1`, coupé par défaut ; il faut aussi
//! `LARP_HNH_LONGUES`).
//!
//! Le relevé n'écrit que les images bien plus longues que leurs voisines. Dans la partie du 28 décembre (13h44), deux sur
//! trois des images les plus longues n'en avaient donc aucun, et la moitié de leur temps perdu restait « le rendu du jeu,
//! ou l'attente de nos envois » : pas séparés, donc sans remède.
//!
//! Ici, chaque image laisse ce que le relevé sait déjà d'elle : ce que le fil qui présente a attendu de nos envois, ce que
//! notre fil d'envoi a attendu lui-même, et le processeur de ceux qui la font. Rien de plus n'est lu : une centaine
//! d'octets par image, écrits par le fil du relevé, sur un cœur économe.

use std::fmt::Write as _;
use std::io::Write;

use super::{Releve, Suivi};
use crate::stall::Doing;

const ENTETE: &str = "image,mur_ms,duree_us,images,attend_envois_us,attend_traduction_us,attend_vues_us,cree_us,envoie_us,presentation_us,\
                      sommeil_us,simulation_us,presente_us,envoi_us,traducteurs_us,lecteurs_us,pilote_us,programme_us,lectures,octets,pages\n";
/// Une partie de quatre heures à 35 images par seconde (moins de 60 Mo).
const LE_PLUS: usize = 500_000;

pub(super) struct Images<S: Write> {
    sortie: S,
    ecrites: usize,
    ligne: String,
}

/// `<longues>-images.csv`, si on le demande.
pub(super) fn demander(longues: &str) -> Option<Images<std::io::BufWriter<std::fs::File>>> {
    Images::neuves(super::a_cote(longues, "images", "LARP_HNH_LONGUES_IMAGES")?).ok()
}

/// Dans quelle colonne va le processeur d'un fil : la simulation, celui qui présente, notre fil d'envoi, nos traducteurs,
/// nos lecteurs, les programmes que le pilote refait.
fn colonne(nom: &str, presente: bool) -> Option<usize> {
    match nom {
        _ if presente => Some(1),
        "title-main" => Some(0),
        "larp-submit-ahead" => Some(2),
        "D3D Background Thread" => Some(5),
        _ if nom.starts_with("larp-list-") => Some(3),
        _ if nom.starts_with("dstorage") => Some(4),
        _ => None,
    }
}

impl<S: Write> Images<S> {
    fn neuves(mut sortie: S) -> std::io::Result<Self> {
        sortie.write_all(ENTETE.as_bytes())?;
        Ok(Self { sortie, ecrites: 0, ligne: String::new() })
    }

    /// Les `images` images qui finissent par `numero` ont duré `duree` µs, et `r` dit ce que chacun y a pris.
    pub(super) fn finie(&mut self, suivi: &Suivi, numero: u64, duree: u64, images: u64, r: &Releve) -> std::io::Result<()> {
        if self.ecrites == LE_PLUS {
            return Ok(());
        }
        self.ecrites += 1;
        let presente = super::piles::presente();
        let mut pris = [0u64; 6];
        let mut envoi = 0;
        for (f, us) in suivi.fils.iter().zip(&r.fils) {
            if f.nom == "larp-submit-ahead" {
                envoi = f.fil.tid;
            }
            if let Some(c) = colonne(&f.nom, f.fil.tid == presente) {
                pris[c] += us;
            }
        }
        let attendu = |tid: u32, cause: Doing| -> u64 {
            suivi.attentes.iter().zip(&r.attentes).filter(|((de, _), _)| *de == tid).map(|(_, causes)| causes[cause as usize]).sum()
        };
        let de_tous = |cause: Doing| -> u64 { r.attentes.iter().map(|causes| causes[cause as usize]).sum() };
        let mur = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        self.ligne.clear();
        let _ = write!(
            self.ligne,
            "{numero},{mur},{duree},{images},{},{},{},{},{},{},{}",
            attendu(presente, Doing::SendsWait),
            attendu(envoi, Doing::ListsWait),
            attendu(envoi, Doing::PassWait),
            attendu(envoi, Doing::Making),
            attendu(envoi, Doing::Sending),
            // Par le fil du jeu, ou par le nôtre à sa place.
            de_tous(Doing::Presenting),
            de_tous(Doing::ReflexSleep)
        );
        // Le processeur de chacun, puis du programme ; les lectures et leurs octets ([`super::TOUT`]).
        for v in pris.into_iter().chain([r.tout[0], r.tout[5], r.tout[4], r.tout[3]]) {
            let _ = write!(self.ligne, ",{v}");
        }
        self.ligne.push('\n');
        self.sortie.write_all(self.ligne.as_bytes())
    }

    pub(super) fn rendre(&mut self) -> std::io::Result<()> {
        self.sortie.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hnh_essais::Fil;
    use crate::hnh_longues::{Compteur, Suivi1, TOUT};
    use crate::stall::THINGS;

    #[test]
    fn chaque_fil_va_dans_sa_colonne() {
        assert_eq!(["title-main", "larp-submit-ahead", "larp-list-3", "dstorage 11", "D3D Background Thread"].map(|n| colonne(n, false)), [0, 2, 3, 4, 5].map(Some));
        assert_eq!((colonne("", true), colonne("title-main", true)), (Some(1), Some(1)), "celui qui présente d'abord");
        assert_eq!((colonne("", false), colonne("larp-relay", false)), (None, None));
    }

    /// Une image, de bout en bout : les colonnes sont celles de l'entête, et chaque nombre est à la sienne.
    #[test]
    fn une_ligne_dit_ce_que_l_image_a_pris() {
        // SAFETY: sans condition.
        let moi = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
        // Des poignées vraies, toutes du même fil : seuls les noms comptent ici, et personne ne présente.
        let un = |nom: &str| Suivi1 { fil: Fil::ouvrir(moi).unwrap(), nom: nom.into(), compteur: Compteur::default() };
        let noms = ["title-main", "larp-submit-ahead", "larp-list-0", "larp-list-1", "dstorage 0", "D3D Background Thread", "autre"];
        let mut s = Suivi { fils: noms.map(un).into(), ..Default::default() };
        s.attentes.push((moi, std::array::from_fn(|_| Compteur::default())));
        let mut causes = [0; THINGS];
        for (cause, us) in [(Doing::ListsWait, 11), (Doing::PassWait, 12), (Doing::Making, 13), (Doing::Sending, 14), (Doing::ReflexSleep, 15), (Doing::Presenting, 16), (Doing::CardWait, 999)] {
            causes[cause as usize] = us;
        }
        let mut tout = [0; TOUT.len()];
        (tout[0], tout[4], tout[5]) = (90_000, 6_000_000, 946);
        let r = Releve { fils: vec![20_000, 8_000, 300, 400, 5_000, 700, 60], tout, attentes: vec![causes] };
        let mut i = Images::neuves(Vec::new()).unwrap();
        i.finie(&s, 42, 25_300, 1, &r).unwrap();
        let texte = String::from_utf8(i.sortie).unwrap();
        let l: Vec<Vec<&str>> = texte.lines().map(|l| l.split(',').collect()).collect();
        assert_eq!((l.len(), l[0].len()), (2, l[1].len()));
        let v = |nom: &str| l[1][l[0].iter().position(|c| *c == nom).unwrap()];
        assert_eq!([v("image"), v("duree_us"), v("images")], ["42", "25300", "1"]);
        assert_eq!([v("attend_traduction_us"), v("attend_vues_us"), v("cree_us"), v("envoie_us"), v("sommeil_us"), v("presentation_us")], ["11", "12", "13", "14", "15", "16"]);
        assert_eq!([v("attend_envois_us"), v("presente_us")], ["0"; 2], "personne ne présente ici");
        assert_eq!([v("simulation_us"), v("envoi_us"), v("traducteurs_us"), v("lecteurs_us"), v("pilote_us")], ["20000", "8000", "700", "5000", "700"]);
        assert_eq!([v("programme_us"), v("lectures"), v("octets")], ["90000", "946", "6000000"]);
    }
}
