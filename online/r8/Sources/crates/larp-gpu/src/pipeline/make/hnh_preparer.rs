//! HNH 1.16.1, 31 déc. 2026 : fabriquer hors du jeu les programmes de la carte qu'une partie dessine.
//!
//! `vodka hnh-preparer` (`apps/larp`), que le launcher lance avant la première partie en ligne. La liste vient des dossiers
//! de `LARP_HNH_DESSINS_CONNUS` et du dossier de cache d'ici : les programmes déjà dessinés, leurs variantes au masque et
//! tous les calculs, comme la relecture du lancement ([`super::listed`]). Une description ne contient que des empreintes et
//! des états ; les programmes eux-mêmes sont ceux du joueur, lus dans ses fichiers du jeu ([`Preparation::donner`]).
//!
//! Chacun est fabriqué avec le code de la partie ([`Pending::make`]) : même traduction, même nom, même blob sur le disque.
//! Rien n'est gardé en mémoire. Ce qui est déjà sur le disque est passé, une préparation coupée reprend donc où elle en
//! était.

use super::super::blobs;
use super::super::created::{self, Listed, StoredShader};
use super::*;

/// Ce qu'il y a à fabriquer, et les programmes du jeu qu'il faut encore trouver.
pub struct Preparation {
    liste: Vec<Listed>,
    programmes: HashMap<String, StoredShader>,
    absents: HashSet<String>,
    trouves: Vec<Vec<u8>>,
}

/// Comment une préparation s'est finie.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fin {
    /// Prêts sur le disque.
    pub prets: usize,
    /// Refusés par la carte ou par la traduction.
    pub refuses: usize,
    /// Décrits, mais dont un programme n'est pas dans les fichiers lus.
    pub introuvables: usize,
}

fn est_un_calcul(shaders: &[(&'static str, String)]) -> bool {
    matches!(shaders, [seul] if seul.0 == "compute")
}

impl Preparation {
    /// Lit les listes. Vide quand aucun dossier n'en donne.
    pub fn lire() -> Preparation {
        let mut liste = created::list();
        created::add_known_elsewhere(&mut liste);
        Self::parmi(liste, prior_draws(), prior_quads())
    }

    fn parmi(mut liste: Vec<Listed>, dessines: &HashSet<String>, variantes: &HashSet<String>) -> Preparation {
        let mut vus = HashSet::new();
        liste.retain(|r| {
            if r.shaders.is_empty() {
                return false;
            }
            let cle = r.key();
            (est_un_calcul(&r.shaders) || drawn_history(&cle, dessines, variantes).0) && vus.insert(cle)
        });
        let (programmes, absents) = {
            let voulus: HashSet<&str> = liste.iter().flat_map(|r| r.shaders.iter().map(|(_, h)| h.as_str())).collect();
            let mut programmes = created::selected_containers(&voulus);
            created::add_containers_elsewhere(&mut programmes, &voulus);
            let absents = voulus.into_iter().filter(|h| !programmes.contains_key(*h)).map(str::to_owned).collect();
            (programmes, absents)
        };
        Preparation { liste, programmes, absents, trouves: Vec::new() }
    }

    /// Combien de programmes de la carte sont décrits.
    pub fn decrits(&self) -> usize {
        self.liste.len()
    }

    /// Combien de programmes du jeu restent à trouver.
    pub fn a_trouver(&self) -> usize {
        self.absents.len()
    }

    /// Un programme lu dans les fichiers du jeu. Faux quand il n'en manque plus : la lecture peut s'arrêter.
    pub fn donner(&mut self, octets: &[u8]) -> bool {
        if !self.absents.is_empty() {
            let empreinte = blake3::hash(octets);
            let court = empreinte.to_hex()[..16].to_owned();
            if self.absents.remove(&court) {
                self.trouves.push(octets.to_vec());
                self.programmes.insert(court, StoredShader::Bytes(empreinte, octets.to_vec()));
            }
        }
        !self.absents.is_empty()
    }

    /// Range les programmes trouvés dans `dossier`, un des dossiers connus : au prochain lancement, la relecture prépare
    /// aussi ceux que le jeu ne décrit qu'en jouant. Rien de trouvé : rien d'écrit.
    pub fn ranger(&mut self, dossier: &std::path::Path) -> std::io::Result<usize> {
        let trouves = std::mem::take(&mut self.trouves);
        if !trouves.is_empty() {
            created::ranger_containers(dossier, &trouves)?;
        }
        Ok(trouves.len())
    }

    /// Fabrique tout à `fils` fils, et dit où on en est (`avance(faits, total)`), deux fois par seconde.
    pub fn fabriquer(self, fils: usize, avance: &(dyn Fn(usize, usize) + Sync)) -> Fin {
        let (file, introuvables) = self.resoudre(prior_draws(), prior_quads());
        let mut fin = fabriquer(file, fils, avance, |p| p.make_caught());
        // L'écriture des blobs suit : sans elle, rien ne serait gardé.
        let debut = Instant::now();
        while blobs::en_attente() != 0 && debut.elapsed() < Duration::from_secs(180) {
            blobs::end();
        }
        fin.introuvables = introuvables;
        fin
    }

    /// Les programmes de la carte à fabriquer, les calculs d'abord : ce sont les plus longs.
    fn resoudre(self, dessines: &HashSet<String>, variantes: &HashSet<String>) -> (VecDeque<Arc<Pending>>, usize) {
        let Preparation { liste, mut programmes, .. } = self;
        let mut file = VecDeque::new();
        let mut introuvables = 0;
        for r in liste {
            let shaders: Option<Vec<Arc<Shader>>> =
                r.shaders.iter().map(|(stage, h)| programmes.get_mut(h).map(|s| s.resolve(stage))).collect();
            let Some(shaders) = shaders else {
                introuvables += 1;
                continue;
            };
            let p = Arc::new(Pending::new(shaders, r.graphics()));
            if listed_quad_key(&r.shaders, &p).as_ref() != p.key() {
                // Le même contenu a servi sous un autre étage : le jeu le décrira lui-même.
                introuvables += 1;
                continue;
            }
            if p.computes() {
                file.push_front(p);
                continue;
            }
            // Sans rang, il n'est fabriqué que pour son blob, et passé s'il y est déjà ([`Pending::make`]).
            p.preload_tier.store(TIER_NONE, Ordering::Relaxed);
            let variante = drawn_history(p.key(), dessines, variantes).1.then(|| Arc::new(Pending::quad_of(&p)));
            file.push_back(p);
            file.extend(variante);
        }
        (file, introuvables)
    }
}

fn fabriquer(
    file: VecDeque<Arc<Pending>>,
    fils: usize,
    avance: &(dyn Fn(usize, usize) + Sync),
    faire: impl Fn(&Pending) + Sync,
) -> Fin {
    let total = file.len();
    let file = Mutex::new(file);
    let [faits, refuses] = [const { AtomicUsize::new(0) }; 2];
    let finis = AtomicUsize::new(0);
    let fils = fils.clamp(1, 32).min(total.max(1));
    avance(0, total);
    std::thread::scope(|portee| {
        for i in 0..fils {
            let (file, faits, refuses, finis, faire) = (&file, &faits, &refuses, &finis, &faire);
            let travail = move || {
                // La file d'écriture est bornée : attendre une place plutôt que perdre un blob.
                blobs::waits_for_room();
                loop {
                    // Le premier fil avance toujours ; les autres s'arrêtent quand la mémoire manque.
                    let places = effective_compile_slots(fils, avail_memory_headroom().map(|(a, b)| a.min(b)));
                    let suivant = {
                        let mut file = file.lock().unwrap_or_else(|e| e.into_inner());
                        if file.is_empty() {
                            break;
                        }
                        if i < places { file.pop_front() } else { None }
                    };
                    let Some(p) = suivant else {
                        std::thread::sleep(Duration::from_millis(250));
                        continue;
                    };
                    faire(&p);
                    if matches!(p.made.get(), Some(None)) {
                        refuses.fetch_add(1, Ordering::Relaxed);
                    }
                    faits.fetch_add(1, Ordering::Relaxed);
                }
                finis.fetch_add(1, Ordering::Relaxed);
            };
            let lance = super::super::worker_builder().name(format!("larp-hnh-preparer-{i}")).spawn_scoped(portee, travail);
            if lance.is_err() {
                finis.fetch_add(1, Ordering::Relaxed);
            }
        }
        let mut dits = 0;
        while finis.load(Ordering::Relaxed) < fils {
            std::thread::sleep(Duration::from_millis(500));
            let n = faits.load(Ordering::Relaxed);
            if n != dits {
                dits = n;
                avance(n, total);
            }
        }
    });
    let (faits, refuses) = (faits.into_inner(), refuses.into_inner());
    avance(faits, total);
    Fin { prets: faits - refuses, refuses, introuvables: 0 }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn file(n: usize) -> VecDeque<Arc<Pending>> {
        (0..n).map(|_| Arc::new(Pending::new(Vec::new(), None))).collect()
    }

    /// L'avancement monte jusqu'au total, chaque programme est fait une fois, et un refus se compte.
    #[test]
    fn tout_est_fait_une_fois_et_l_avancement_finit_au_total() {
        let vus = Mutex::new(Vec::new());
        let passages = AtomicUsize::new(0);
        let fin = fabriquer(file(50), 4, &|n, total| vus.lock().unwrap().push((n, total)), |p| {
            if passages.fetch_add(1, Ordering::Relaxed) % 10 == 0 {
                let _ = p.made.set(None);
            }
        });
        assert_eq!(passages.into_inner(), 50);
        assert_eq!(fin, Fin { prets: 45, refuses: 5, introuvables: 0 });
        let vus = vus.into_inner().unwrap();
        assert_eq!((vus[0], *vus.last().unwrap()), ((0, 50), (50, 50)));
        assert!(vus.windows(2).all(|p| p[0].0 <= p[1].0));
    }

    #[test]
    fn rien_a_faire_finit_tout_de_suite() {
        assert_eq!(fabriquer(file(0), 8, &|_, total| assert_eq!(total, 0), |_| panic!("vide")), Fin::default());
    }

    /// Les calculs et ce qui a été dessiné, rien d'autre ; chaque programme du jeu se trouve une fois.
    #[test]
    fn la_liste_garde_les_calculs_et_les_dessines() {
        let programme = |stage, contenu: &[u8]| Shader {
            stage,
            hash: blake3::hash(contenu).to_hex()[..16].to_owned(),
            cull: false,
            container: contenu.to_vec(),
            builder_spilled: OnceLock::new(),
            translated: OnceLock::new(),
            compile_started: Default::default(),
            unreplaced: OnceLock::new(),
            quad: OnceLock::new(),
        };
        let decrit = |shaders: &[Shader]| {
            let mut r = created::Record::new(false);
            shaders.iter().for_each(|s| r.shader(s));
            created::replay_record(&r)
        };
        let calcul = decrit(&[programme("compute", b"calcul")]);
        let dessine = decrit(&[programme("vertex", b"sommets"), programme("pixel", b"couleurs")]);
        let jamais = decrit(&[programme("vertex", b"sommets"), programme("pixel", b"jamais vu")]);
        let double = decrit(&[programme("compute", b"calcul")]);
        let dessines = HashSet::from([dessine.key()]);
        let mut p = Preparation::parmi(vec![calcul, dessine, jamais, double], &dessines, &HashSet::new());
        assert_eq!(p.decrits(), 2);
        assert_eq!(p.a_trouver(), 3);
        assert!(p.donner(b"jamais vu"));
        assert!(p.donner(b"calcul"));
        assert!(p.donner(b"calcul"));
        assert_eq!(p.a_trouver(), 2);
        assert!(p.donner(b"sommets"));
        assert!(!p.donner(b"couleurs"));
        assert!(!p.donner(b"encore"));
        let (file, introuvables) = p.resoudre(&dessines, &HashSet::new());
        assert_eq!((file.len(), introuvables), (2, 0));
        assert!(file[0].computes() && !file[1].computes());
        assert_eq!(file[1].preload_tier(), TIER_NONE);
    }

    /// Pas un essai : l'outil qui fait la liste embarquée par le launcher (`images.connus`).
    /// `HNH_LISTE_SOURCES=<pipelines>[;<pipelines>]`, lus seulement ; `HNH_LISTE_SORTIE=<dossier absent>`.
    #[test]
    #[ignore = "outil HNH : HNH_LISTE_SOURCES et HNH_LISTE_SORTIE"]
    fn faire_la_liste() {
        let sources = std::env::var("HNH_LISTE_SOURCES").expect("HNH_LISTE_SOURCES");
        let sources: Vec<std::path::PathBuf> = sources.split(';').map(Into::into).collect();
        let sortie = std::path::PathBuf::from(std::env::var_os("HNH_LISTE_SORTIE").expect("HNH_LISTE_SORTIE"));
        let [mut dessines, mut variantes]: [HashSet<String>; 2] = Default::default();
        for source in &sources {
            let [d, v] = created::keys_in(source);
            println!("SOURCE dessines={} variantes={}", d.len(), v.len());
            dessines.extend(d);
            variantes.extend(v);
        }
        let garder = |cle: &str, calcul| calcul || drawn_history(cle, &dessines, &variantes).0;
        let [dessins, calculs] = created::extract(&sources, &sortie, garder, [&dessines, &variantes]).unwrap();
        println!("LISTE dessins={dessins} calculs={calculs} dessines={} variantes={}", dessines.len(), variantes.len());
        assert!(dessins > 1000 && calculs > 1000);
    }

    /// Les programmes trouvés se relisent comme ceux d'un dossier de cache.
    #[test]
    fn les_programmes_trouves_se_relisent() {
        let dossier = std::env::temp_dir().join(format!("larp-hnh-preparer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        let mut p = Preparation {
            liste: Vec::new(),
            programmes: HashMap::new(),
            absents: [&b"un"[..], b"deux"].iter().map(|b| blake3::hash(b).to_hex()[..16].to_owned()).collect(),
            trouves: Vec::new(),
        };
        assert_eq!(p.ranger(&dossier).unwrap(), 0);
        assert!(!dossier.exists());
        p.donner(b"un");
        p.donner(b"deux");
        assert_eq!(p.ranger(&dossier).unwrap(), 2);
        assert_eq!(created::containers_de(&dossier).len(), 2);
        // Une seconde fois : rien de neuf, rien n'est touché.
        assert_eq!(p.ranger(&dossier).unwrap(), 0);
        assert_eq!(created::containers_de(&dossier).len(), 2);
        std::fs::remove_dir_all(&dossier).unwrap();
    }
}
