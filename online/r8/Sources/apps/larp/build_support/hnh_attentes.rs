//! HNH : deux versions des ombres de lampes par rayons (`LARP_HNH_OMBRES_LAMPES`,
//! `crates/larp-gpu/src/shader_replace/hnh_attentes.rs`) : `1`, des attentes entre les points d'un groupe ; `2`, les mêmes
//! attentes et la visibilité rangée telle que l'éclairage la lit.
//!
//! Dans quatre programmes de `shaders/replace`, les 32 points d'un groupe s'échangent leurs résultats par la mémoire du
//! groupe sans jamais s'attendre. Sur la console ils avancent toujours ensemble ; Direct3D 12 ne le promet pas. Rien n'est
//! recopié ici : la source de chacun est relue, une attente est posée devant chaque ligne dite plus bas, et le résultat
//! est compilé à part, dans `target/shader-replace/hnh-attentes`. Les programmes d'origine ne changent pas.
//!
//! Sept programmes rangent la visibilité d'un carreau détaillé point par point, par sa racine carrée, et la relisent en
//! l'élevant au carré. L'éclairage (`TL_PS_*`, par exemple 1cd9bc634417a981) lit cette place comme la valeur d'un carreau
//! uni, octet / 255, sans carré : à ombre égale, un carreau détaillé est plus clair que son voisin uni (0,7 au lieu de 0,5),
//! et un point éclairé une fois puis à l'ombre y garde un dixième de la lampe, parce que les arrondis le bloquent là.
//! `hnh-droites` range la valeur elle-même dans les sept à la fois, avec les règles de [`OUTILS`].
//!
//! Les deux lissages ont un défaut de plus, corrigé là aussi. Un point sans passé (âge 0 : il vient d'apparaître derrière une
//! silhouette, ou un rayon de son groupe a touché un objet qui bouge) y reçoit la SOMME de neuf visibilités du carreau, que
//! rien ne divise : jusqu'à 189 au lieu de 63. Sur la console, l'octet est « âge au-dessus de la valeur » : la valeur y garde
//! ses six bits du bas et le reste passe dans l'âge, tous deux faux d'un point à l'autre ; ici la valeur est au-dessus de
//! l'âge (#2806), et tout déborde de l'octet : la lampe est à fond, avec l'âge le plus grand, sur tout le groupe (de 8 points
//! sur 8 à 16 sur 16, selon le nombre de points par rayon). [`moyenne`] y met la moyenne.
//!
//! Dans 002e93a6cc2aa355 et dbdbf36298727135, un carreau dont les 32 premiers points se valent passait pour uni quoi que
//! disent 31 des 32 autres : le vote qui le décide était à droite d'un `&&` ([`entre_tous`]).
//!
//! Une ligne introuvable, ou trouvée deux fois, arrête la construction : la source a changé, les repères sont à revoir.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Le dossier des versions avec attentes, dans celui des remplacements.
const ATTENTES: &str = "hnh-attentes";

/// Celui des versions qui ont aussi la visibilité rangée droite.
const DROITES: &str = "hnh-droites";

pub const DOSSIERS: [&str; 2] = [ATTENTES, DROITES];

/// Pour la mémoire du groupe et pour les images : le drapeau d'un carreau est dans une image, lu puis remis à zéro par les
/// 32 points : sans attente, le premier arrivé l'efface pour les autres.
const ATTENTE: &str = "AllMemoryBarrierWithGroupSync(); // HNH";

/// Par programme, le début des lignes devant lesquelles tout le groupe s'attend.
const PROGRAMMES: [(&str, &[&str]); 4] = [
    // Un rayon pour quatre points : entre la lecture du drapeau du carreau et sa remise à zéro ; après les mises à zéro ;
    // avant la première relecture ; avant et après la seconde mise à zéro ; avant les secondes relectures ; après ce qu'écrit
    // le premier point du carreau.
    (
        "0e64f14fae060d04",
        &[
            "heap_rwtex2d(min(asuint(asfloat(_54.Load<uint>((_167 >> 2u) * 4 + 0))), 999999u))[uint2(_302, _303)] = 0.0f.xxxx;",
            "uint _19218;",
            "uint _19228 = _91[_19208];",
            "_91[_19208] = 4294967295u;@2",
            "InterlockedAdd(_91[_19213], ",
            "uint _19240 = _91[_19213];",
            "float _19571 = float(_19166);",
        ],
    ),
    // Un rayon pour huit points : les mêmes.
    (
        "96ccb14ef981fd85",
        &[
            "heap_rwtex2d(min(asuint(asfloat(_54.Load<uint>((_260 >> 2u) * 4 + 0))), 999999u))[uint2(_287, _286)] = 0.0f.xxxx;",
            "uint _22273;",
            "uint _22285 = _92[_22263];",
            "_92[_22263] = 4294967295u;@2",
            "InterlockedAdd(_92[_22268], ",
            "uint _22295 = _92[_22268];",
            "uint _22644 = min((((_118 + 576u) >> 5u) << 2u), 2147483584u);",
        ],
    ),
    // Un rayon pour deux points, et le nombre choisi point par point : une écriture du premier point, relue par tous.
    ("002e93a6cc2aa355", &["float _17872 = float(_17485);"]),
    ("dbdbf36298727135", &["float _33660 = float(_33228);"]),
];

/// Ceux où la question « tous pareils ? » d'un carreau est à droite d'un `&&`, deux fois chacun.
const ENTRE_TOUS: [&str; 2] = ["002e93a6cc2aa355", "dbdbf36298727135"];

/// Les programmes qui rangent la visibilité point par point, le nombre de lignes qui la rangent et de celles qui la relisent.
const RANGEMENTS: [(&str, usize, usize); 7] = [
    ("0e64f14fae060d04", 4, 4),
    ("96ccb14ef981fd85", 4, 8),
    ("002e93a6cc2aa355", 2, 2),
    ("dbdbf36298727135", 2, 2),
    ("07c93bfb77fecebb", 1, 1),
    ("b1eb5db361c10621", 2, 9),
    ("c07823591d4c66c0", 2, 9),
];

/// Ce qu'une ligne qui range et une ligne qui relit contiennent.
const RANGE: &str = "mad(63.0f";
const RELIT: &str = "0.01587301678955554962158203125f *";

/// Les règles du rangement droit, en tête de chaque source. Un octet : la valeur sur 63 au-dessus de l'âge, 0 à 3.
/// - Sous 3,5 / 255, l'ombre est pleine : sans cela, 1 / 63 mélangé à l'ombre s'arrondit à 1 / 63 et ne s'éteint jamais.
/// - L'éclairage lit l'octet entier, l'âge compris. Un point stable a l'âge 3 : dans la moitié sombre, les deux bits de l'âge
///   sont donc inversés, et l'ombre pleine se range 0 comme le plein éclairage se range 255. La même règle rend l'octet
///   d'avant à la relecture : aucun âge n'est perdu, 0 (« pas de passé ») compris.
const OUTILS: &str = "\
// HNH : rangement droit (apps/larp/build_support/hnh_attentes.rs).
float hnh_range(float v) { return v < 0.01372549f ? 0.0f : v; }
uint hnh_ages(uint o) { return o < 128u ? o ^ 3u : o; }
";

/// Les deux lissages : la ligne qui choisit la somme de neuf visibilités pour un point sans passé, cette somme, et le début de
/// la ligne qui range le résultat.
const SOMMES: [(&str, &str, &str, &str); 2] = [
    ("b1eb5db361c10621", "uint _5349 = _4913 ? asuint(_5347) : _4852;", "_5347", "uint _5377 = ("),
    ("c07823591d4c66c0", "uint _5351 = _4915 ? asuint(_5349) : _4854;", "_5349", "uint _5379 = ("),
];

/// Un neuvième.
const NEUVIEME: &str = "0.111111111938953399658203125f";

/// Ce que ces programmes incluent.
const INCLUS: &str = "trace_shadow_rays.hlsli";

/// La source avec une attente devant chaque repère. `@2` : la deuxième des deux lignes qui commencent ainsi.
fn avec_attentes(source: &str, reperes: &[&str]) -> Result<String, String> {
    let mut lignes: Vec<String> = source.lines().map(str::to_owned).collect();
    for repere in reperes {
        let (debut, rang, combien) = match repere.strip_suffix("@2") {
            Some(debut) => (debut, 1, 2),
            None => (*repere, 0, 1),
        };
        let vues: Vec<usize> =
            lignes.iter().enumerate().filter(|(_, l)| l.trim_start().starts_with(debut)).map(|(n, _)| n).collect();
        if vues.len() != combien {
            return Err(format!("« {debut} » trouvé {} fois au lieu de {combien}", vues.len()));
        }
        let marge: String = lignes[vues[rang]].chars().take_while(|c| c.is_whitespace()).collect();
        lignes.insert(vues[rang], format!("{marge}{ATTENTE}"));
    }
    lignes.push(String::new());
    Ok(lignes.join("\n"))
}

/// La source où un point sans passé reçoit la moyenne des neuf visibilités au lieu de leur somme, et où la valeur rangée ne
/// dépasse plus 63.
fn moyenne(source: &str, choix: &str, somme: &str, range: &str) -> Result<String, String> {
    let mut lignes: Vec<String> = source.lines().map(str::to_owned).collect();
    let seule = |quoi: &str, va: &dyn Fn(&str) -> bool| -> Result<usize, String> {
        let vues: Vec<usize> = lignes.iter().enumerate().filter(|(_, l)| va(l.trim_start())).map(|(n, _)| n).collect();
        if vues.len() == 1 { Ok(vues[0]) } else { Err(format!("« {quoi} » trouvé {} fois au lieu de 1", vues.len())) }
    };
    let choisie = seule(choix, &|l| l == choix)?;
    let rangee = seule(range, &|l| l.starts_with(range) && l.contains(RANGE))?;
    let bornee = lignes[rangee].replacen(range, &format!("{range}min("), 1).replacen(" << 2u)", ", 63u) << 2u)", 1);
    if !bornee.contains(", 63u) << 2u)") {
        return Err(format!("ligne {} : la valeur rangée n'est pas trouvée", rangee + 1));
    }
    lignes[rangee] = bornee;
    lignes[choisie] = lignes[choisie].replacen(somme, &format!("{somme} * {NEUVIEME}"), 1) + " // HNH, moyenne";
    lignes.push(String::new());
    Ok(lignes.join("\n"))
}

/// La source où les deux tests entre les 32 voies sont faits par toutes, avant le `&&`. En HLSL 2021 (`-HV 2021`, `build.rs`),
/// `A && B` ne calcule `B` que dans les voies où `A` est vrai : « les seconds points se valent-ils tous ? » n'était demandé
/// qu'à celles dont le second point vaut déjà le premier, et la réponse était toujours oui. La console le demande à toutes.
fn entre_tous(source: &str) -> Result<String, String> {
    const DEBUT: &str = ") && (((countbits(WaveActiveBallot(";
    const FIN: &str = ").x) != 0u) ? 0u : 1u) != 0u)) ? 4294967295u : 0u;";
    let mut lignes: Vec<String> = Vec::new();
    let mut vues = 0;
    for ligne in source.lines() {
        let trouvee = ligne.split_once(" = (").and_then(|(cible, reste)| {
            let (gauche, droite) = reste.split_once(DEBUT)?;
            Some((cible, gauche, droite.strip_suffix(FIN)?))
        });
        let Some((cible, gauche, vote)) = trouvee else {
            lignes.push(ligne.to_owned());
            continue;
        };
        vues += 1;
        let marge: String = cible.chars().take_while(|c| c.is_whitespace()).collect();
        lignes.push(format!("{marge}bool hnh_tous_{vues} = countbits(WaveActiveBallot({vote}).x) == 0u; // HNH"));
        lignes.push(format!("{cible} = ({gauche}) && hnh_tous_{vues}) ? 4294967295u : 0u;"));
    }
    if vues != 2 {
        return Err(format!("{vues} tests entre voies au lieu de 2"));
    }
    lignes.push(String::new());
    Ok(lignes.join("\n"))
}

/// `x = E;` devient `x = f(E);`, et `x = asfloat(E);` devient `x = asfloat(f(E));`.
fn enveloppe(ligne: &str, f: &str) -> Option<String> {
    let (cible, valeur) = ligne.split_once(" = ")?;
    let valeur = valeur.strip_suffix(';')?;
    Some(match valeur.strip_prefix("asfloat(").and_then(|v| v.strip_suffix(')')) {
        Some(octet) => format!("{cible} = asfloat({f}({octet}));"),
        None => format!("{cible} = {f}({valeur});"),
    })
}

/// La ligne où `_12 * _12` devient `_12` ; rien si elle n'a pas un tel carré.
fn sans_carre(ligne: &str) -> Option<String> {
    let nom = |c: char| c == '_' || c.is_ascii_alphanumeric();
    ligne.match_indices(" * ").find_map(|(ou, signe)| {
        let avant = &ligne[..ou];
        let debut = avant.char_indices().rev().take_while(|(_, c)| nom(*c)).last().map_or(ou, |(p, _)| p);
        let mot = &avant[debut..];
        let reste = ligne[ou + signe.len()..].strip_prefix(mot)?;
        (mot.starts_with('_') && !reste.starts_with(nom)).then(|| format!("{avant}{reste}"))
    })
}

/// La ligne où est lu l'octet que relit la ligne `n` : une à quatre lignes plus haut, `uint _12 = asuint(heap_….Load(…).x);`.
fn octet_relu(lignes: &[String], n: usize) -> Option<usize> {
    let lue = (n.saturating_sub(4)..n).rev().find(|&m| lignes[m].contains(" = asuint(heap_"))?;
    let octet = lignes[lue].trim_start().strip_prefix("uint ")?.split_once(" = ")?.0;
    let decale = format!("({octet} >> 2u)");
    lignes[lue + 1..n].iter().any(|l| l.contains(&decale)).then_some(lue)
}

/// La source qui range la visibilité elle-même : chaque ligne qui range perd sa racine, chaque relecture son carré, qui la
/// suit de six lignes au plus, avec les règles d'[`OUTILS`].
fn droite(source: &str, ecritures: usize, relectures: usize) -> Result<String, String> {
    let mut lignes: Vec<String> = source.lines().map(str::to_owned).collect();
    let (mut ecrites, mut relues) = (0, 0);
    for n in 0..lignes.len() {
        if lignes[n].contains(RANGE) && lignes[n].contains("sqrt(") {
            let rangee = enveloppe(&lignes[n].replacen("sqrt(", "hnh_range(", 1), "hnh_ages");
            lignes[n] = rangee.ok_or_else(|| format!("ligne {} : ce n'est pas une affectation", n + 1))?;
            ecrites += 1;
        }
        if lignes[n].contains(RELIT) {
            let Some(lue) = octet_relu(&lignes, n) else {
                return Err(format!("ligne {} : l'octet relu n'est pas trouvé", n + 1));
            };
            let relue = enveloppe(&lignes[lue], "hnh_ages");
            lignes[lue] = relue.ok_or_else(|| format!("ligne {} : ce n'est pas une affectation", lue + 1))?;
            let fin = lignes.len().min(n + 7);
            let trouve = (n + 1..fin).find_map(|m| sans_carre(&lignes[m]).map(|l| (m, l)));
            let Some((ou, sans)) = trouve else {
                return Err(format!("ligne {} : pas de carré après la relecture", n + 1));
            };
            lignes[ou] = sans;
            relues += 1;
        }
    }
    if (ecrites, relues) != (ecritures, relectures) {
        return Err(format!("{ecrites} écritures et {relues} relectures au lieu de {ecritures} et {relectures}"));
    }
    lignes.push(String::new());
    Ok(format!("{OUTILS}{}", lignes.join("\n")))
}

/// Les programmes d'un des deux dossiers.
fn programmes(dossier: &str) -> Vec<&'static str> {
    if dossier == DROITES {
        RANGEMENTS.iter().map(|r| r.0).collect()
    } else {
        PROGRAMMES.iter().map(|p| p.0).collect()
    }
}

/// La source d'un programme pour un des deux dossiers, à partir de celle de la base.
fn fabriquer(dossier: &str, empreinte: &str, source: &str) -> Result<String, String> {
    let mut texte = source.to_owned();
    if ENTRE_TOUS.contains(&empreinte) {
        texte = entre_tous(&texte)?;
    }
    if let Some((_, reperes)) = PROGRAMMES.iter().find(|p| p.0 == empreinte) {
        texte = avec_attentes(&texte, reperes)?;
    }
    if dossier == DROITES
        && let Some((_, choix, somme, range)) = SOMMES.iter().find(|s| s.0 == empreinte)
    {
        texte = moyenne(&texte, choix, somme, range)?;
    }
    if dossier == DROITES
        && let Some((_, ecritures, relectures)) = RANGEMENTS.iter().find(|r| r.0 == empreinte)
    {
        texte = droite(&texte, *ecritures, *relectures)?;
    }
    Ok(texte)
}

fn date(chemin: &Path) -> Option<SystemTime> {
    std::fs::metadata(chemin).and_then(|m| m.modified()).ok()
}

/// Fabrique dans `travail`, un dossier par version, les sources de celles qui manquent ou ne sont plus à jour dans `sortie` ;
/// rend chacune avec le fichier où la compiler. `inclus` : la date du plus récent des fichiers inclus.
pub fn a_refaire(
    sources: &Path,
    travail: &Path,
    sortie: &Path,
    inclus: Option<SystemTime>,
) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let dire = |chemin: &Path, e: std::io::Error| format!("{}: {e}", chemin.display());
    let regle = date(&Path::new(env!("CARGO_MANIFEST_DIR")).join("build_support").join("hnh_attentes.rs"));
    let mut refaire = Vec::new();
    for dossier in DOSSIERS {
        let (travail, sortie) = (travail.join(dossier), sortie.join(dossier));
        for d in [&travail, &sortie] {
            std::fs::create_dir_all(d).map_err(|e| dire(d, e))?;
        }
        let inclusion = sources.join(INCLUS);
        std::fs::copy(&inclusion, travail.join(INCLUS)).map_err(|e| dire(&inclusion, e))?;
        for empreinte in programmes(dossier) {
            let nom = format!("{empreinte}.compute.hlsl");
            let source = sources.join(&nom);
            let but = sortie.join(format!("{empreinte}.compute.dxil"));
            let faite = date(&but);
            if faite.is_some() && faite >= date(&source) && faite >= inclus && faite >= regle {
                continue;
            }
            let texte = std::fs::read_to_string(&source).map_err(|e| dire(&source, e))?;
            let texte = fabriquer(dossier, empreinte, &texte)
                .map_err(|e| format!("{}: {dossier} : {e}", source.display()))?;
            let fabriquee = travail.join(&nom);
            std::fs::write(&fabriquee, texte).map_err(|e| dire(&fabriquee, e))?;
            refaire.push((fabriquee, but));
        }
    }
    Ok(refaire)
}

/// Les versions compilées d'un des deux dossiers.
pub fn faites(sortie: &Path, dossier: &str) -> Vec<PathBuf> {
    programmes(dossier).iter().map(|e| sortie.join(dossier).join(format!("{e}.compute.dxil"))).collect()
}
