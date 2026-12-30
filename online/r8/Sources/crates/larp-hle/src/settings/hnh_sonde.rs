//! HNH, 29 déc. 2026 : les réglages du jeu que la sonde change pendant ses fenêtres (`LARP_HNH_PASSES_SONDE`,
//! [`larp_gpu::hnh_passes`], coupée par défaut), pour savoir en une seule partie automatique ce que chacun coûte.
//!
//! Le même chemin qu'un choix du menu qui vaut tout de suite, sauf que rien n'est écrit dans `settings.ini` : à la fin
//! de la fenêtre, le choix du joueur revient, ou la valeur du jeu s'il n'en a pas fait. Ne sont acceptés que les
//! réglages que le jeu prend sans refaire ses images ni redémarrer ([`When::Now`]), et aucun de ceux qu'une variable de
//! lancement impose.

use std::sync::atomic::{AtomicUsize, Ordering};

use larp_game::settings::{Target, When};

use super::{Opt, Pick, QUEUED, State, ours, parse, state};

/// Le groupe vu au dernier passage.
static VU: AtomicUsize = AtomicUsize::new(0);

/// À chaque image, là où le jeu accepte une nouvelle valeur ([`super::asking`]).
#[inline]
pub(super) fn tourner() {
    let groupe = larp_gpu::hnh_passes::groupe();
    if groupe != VU.load(Ordering::Relaxed) {
        changer(groupe);
    }
}

#[cold]
fn changer(groupe: usize) {
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    let avant = VU.swap(groupe, Ordering::Relaxed);
    for refus in passer(s, larp_gpu::hnh_passes::reglages(avant), larp_gpu::hnh_passes::reglages(groupe)) {
        tracing::warn!(
            "sonde (HNH, LARP_HNH_PASSES_SONDE) : groupe {groupe}, {refus} : cette fenêtre ne mesure pas ce réglage"
        );
    }
}

/// Les réglages de `fin` reviennent au choix du joueur, puis ceux de `debut` prennent la valeur de leur fenêtre. Rend
/// ceux de `debut` qui ne peuvent pas la prendre, et pourquoi ; ceux-là ne changent pas.
fn passer(s: &mut State, fin: &[(String, String)], debut: &[(String, String)]) -> Vec<String> {
    let live = s.live;
    for (cle, valeur) in fin {
        // Refusé au début de la fenêtre : rien n'a changé.
        if let Ok((o, _)) = trouver(&mut s.opts, live, cle, valeur) {
            donner(o, o.wanted);
        }
    }
    let mut refus = Vec::new();
    for (cle, valeur) in debut {
        match trouver(&mut s.opts, live, cle, valeur) {
            Ok((o, pick)) => donner(o, pick),
            Err(pourquoi) => refus.push(format!("{cle}={valeur} refusé, {pourquoi}")),
        }
    }
    refus
}

/// Le réglage `cle` et son choix `valeur`, s'il peut changer et revenir pendant que le jeu tourne.
fn trouver<'a>(opts: &'a mut [Opt], live: bool, cle: &str, valeur: &str) -> Result<(&'a mut Opt, Pick), &'static str> {
    let o = opts.iter_mut().find(|o| o.def.key == cle).ok_or("inconnu")?;
    let pick = parse(o.def, valeur).ok_or("ce n'est pas une de ses valeurs")?;
    let du_jeu = matches!(o.def.target, Target::Field { .. } | Target::DrawScale);
    if !du_jeu && !matches!(o.def.target, Target::CrowdDensity | Target::TrafficDensity) {
        return Err("pas un réglage du jeu");
    }
    if o.env.is_some() {
        return Err("une variable de lancement l'impose");
    }
    if o.when(live) != When::Now {
        return Err("il ne change pas sans refaire les images du jeu");
    }
    if matches!(o.def.target, Target::Field { .. }) && o.wanted.is_none() && o.title.is_none() {
        return Err("la valeur du jeu n'est pas encore connue, elle ne pourrait pas revenir");
    }
    Ok((o, pick))
}

fn donner(o: &mut Opt, pick: Pick) {
    if o.def.target.in_block() {
        o.queued = Some(pick);
        QUEUED.store(true, Ordering::Release);
    } else {
        o.running = pick;
        ours(o.def.target, pick.map(|i| o.def.choices[i].value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{file, menu, options};

    fn neuf(texte: &str) -> State {
        let (path, file) = (std::path::PathBuf::new(), file::File::parse(texte));
        let mut opts = options(&path, &file);
        for o in &mut opts {
            (o.title, o.env) = (Some(1.0), None);
        }
        State { path, file, opts, menu: menu::Menu::default(), manager: None, live: true, applied: true }
    }

    fn liste(l: &[(&str, &str)]) -> Vec<(String, String)> {
        l.iter().map(|(c, v)| ((*c).to_owned(), (*v).to_owned())).collect()
    }

    fn en_attente(s: &State) -> Vec<(&'static str, Pick)> {
        s.opts.iter().filter_map(|o| Some((o.def.key, o.queued?))).collect()
    }

    fn choix(s: &State, cle: &str, texte: &str) -> Pick {
        let o = s.opts.iter().find(|o| o.def.key == cle).unwrap();
        Some(o.def.choices.iter().position(|c| c.text == texte).unwrap())
    }

    /// Un groupe donne ses valeurs, sa fin rend le choix du joueur ou la valeur du jeu, et rien d'autre ne bouge : ni
    /// un autre réglage, ni ce que le joueur a choisi, ni le fichier.
    #[test]
    fn une_fenetre_change_puis_rend_le_choix_du_joueur() {
        let mut s = neuf("[picture]\ndraw_scale = 150%\n[untested]\nbvh_quality = ultra\n");
        let ecrit = s.file.text();
        let voulus: Vec<Pick> = s.opts.iter().map(|o| o.wanted).collect();
        let un = liste(&[("bvh_quality", "high"), ("tree_quality", "low")]);
        let deux = liste(&[("draw_scale", "100%"), ("bvh_quality", "low")]);

        assert_eq!(passer(&mut s, &[], &un), [""; 0]);
        assert!(QUEUED.load(Ordering::Acquire), "le jeu ne saurait pas qu'un changement attend");
        let (high, low) = (choix(&s, "bvh_quality", "high"), choix(&s, "tree_quality", "low"));
        assert_eq!(en_attente(&s), [("bvh_quality", high), ("tree_quality", low)]);

        // Le jeu les a pris ; la fenêtre finit : `ultra` du fichier, et la valeur du jeu pour les arbres.
        s.opts.iter_mut().for_each(|o| o.queued = None);
        assert!(passer(&mut s, &un, &[]).is_empty());
        let ultra = choix(&s, "bvh_quality", "ultra");
        assert_eq!(en_attente(&s), [("bvh_quality", ultra), ("tree_quality", None)]);

        // D'un groupe droit à un autre, le même réglage dans les deux : la valeur du second gagne.
        s.opts.iter_mut().for_each(|o| o.queued = None);
        assert!(passer(&mut s, &un, &deux).is_empty());
        let (cent, bas) = (choix(&s, "draw_scale", "100%"), choix(&s, "bvh_quality", "low"));
        let mut attendus = [("draw_scale", cent), ("bvh_quality", bas), ("tree_quality", None)];
        let mut vus = en_attente(&s);
        attendus.sort_by_key(|a| a.0);
        vus.sort_by_key(|a| a.0);
        assert_eq!(vus, attendus);

        assert_eq!(s.opts.iter().map(|o| o.wanted).collect::<Vec<_>>(), voulus);
        assert_eq!(s.file.text(), ecrit);
    }

    /// Les valeurs conseillées dans le rendu (`passes.md`) pour la première partie automatique : toutes acceptées.
    #[test]
    fn les_valeurs_conseillees_sont_acceptees() {
        let mut s = neuf("");
        let conseils = liste(&[
            ("bvh_quality", "high"),
            ("draw_scale", "80%"),
            ("tree_quality", "medium"),
            ("imposter_quality", "medium"),
            ("grass_lod", "1"),
            ("shadow_grass_shadows", "low"),
            ("shadow_long_shadows", "off"),
            ("rt_local_shadows", "low"),
            ("rt_dynamic_shadows", "off"),
            ("rt_lod_light_shadows", "off"),
        ]);
        assert_eq!(passer(&mut s, &[], &conseils), [""; 0]);
        assert_eq!(en_attente(&s).len(), conseils.len());
        // La foule et la circulation aussi ; elles valent pour tout le programme, donc pas changées ici.
        for cle in ["crowd_density", "traffic_density"] {
            assert!(trouver(&mut s.opts, true, cle, "50%").is_ok(), "{cle}");
        }
    }

    /// Ce qui ne peut pas changer puis revenir en pleine partie ne change pas, et le dit.
    #[test]
    fn un_reglage_qui_ne_peut_pas_revenir_est_refuse() {
        let mut s = neuf("");
        let refuses = liste(&[
            ("rien_de_tel", "1"),
            ("bvh_quality", "enorme"),
            ("reflection_quality", "low"),
            ("deepsurface_quality", "low"),
            ("upscaler", "dlss"),
            ("reflex", "off"),
            ("lod_scale", "1"),
            ("grass_lod", "1"),
        ]);
        for o in &mut s.opts {
            match o.def.key {
                "lod_scale" => o.env = Some(("1".to_owned(), 1.0)),
                "grass_lod" => o.title = None,
                _ => {}
            }
        }
        let refus = passer(&mut s, &[], &refuses);
        assert_eq!(refus.len(), refuses.len(), "{refus:?}");
        for ((cle, _), refus) in refuses.iter().zip(&refus) {
            assert!(refus.starts_with(&format!("{cle}=")), "{refus}");
        }
        assert!(passer(&mut s, &refuses, &[]).is_empty());
        assert_eq!(en_attente(&s), []);

        // Sans l'accroche de la mise à jour du jeu, rien ne change en direct.
        s.live = false;
        assert_eq!(passer(&mut s, &[], &liste(&[("bvh_quality", "high")])).len(), 1);
        assert_eq!(en_attente(&s), []);
    }
}
