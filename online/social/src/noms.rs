// SPDX-License-Identifier: GPL-3.0-or-later
//! Distinguer deux joueurs : un court repere (jamais la cle entiere) et les noms qui se ressemblent.
use hnh_contrat::{Empreinte, JoueurId, Participant};
use std::collections::BTreeSet;

/// Six chiffres tires de la cle. Il aide l'oeil ; il ne prouve rien.
pub fn repere(id: &JoueurId) -> String {
    let e = Empreinte::de(&id.0).0;
    format!("{:02x}{:02x}{:02x}", e[0], e[1], e[2])
}

pub fn etiquette(nom: &str, id: &JoueurId) -> String {
    format!("{nom} #{}", repere(id))
}

fn lettre(c: char) -> char {
    // Les formes larges valent les formes simples.
    let c = match c as u32 {
        n @ 0xff01..=0xff5e => char::from_u32(n - 0xfee0).unwrap_or(c),
        _ => c,
    };
    match c.to_lowercase().next().unwrap_or(c) {
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'а' | 'α' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'е' | 'ё' | 'ε' => 'e',
        'i' | 'í' | 'ì' | 'î' | 'ï' | 'і' | 'ι' | '1' | '|' => 'l',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'о' | 'ο' | '0' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'υ' => 'u',
        'ç' | 'с' => 'c',
        'р' | 'ρ' => 'p',
        'х' | 'χ' => 'x',
        'у' | 'ý' => 'y',
        'ѕ' | '5' => 's',
        'ј' => 'j',
        'к' | 'κ' => 'k',
        'ν' => 'v',
        c => c,
    }
}

/// Ce qu'un oeil presse lit : sans casse, sans espaces ni ponctuation, lettres jumelles confondues.
pub fn squelette(nom: &str) -> String {
    let s: String = nom.chars().map(lettre).filter(|c| c.is_alphanumeric()).collect();
    if s.is_empty() {
        return nom.chars().filter(|c| !c.is_whitespace()).collect();
    }
    s.replace("rn", "m").replace("vv", "w")
}

/// Les presents dont le nom se confond avec celui d'un autre present.
pub fn ressemblants(participants: &[Participant]) -> BTreeSet<JoueurId> {
    let presents: Vec<_> = participants.iter().filter(|p| p.present).map(|p| (p.id, squelette(&p.nom))).collect();
    presents.iter().filter(|(id, s)| presents.iter().any(|(autre, t)| autre != id && t == s)).map(|p| p.0).collect()
}
