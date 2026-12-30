// SPDX-License-Identifier: GPL-3.0-or-later
//! Une ligne de texte entre la bibliotheque et le jeu (C++), sans JSON : `module<TAB>k<TAB>cle=valeur<TAB>...`.
//! Un texte commence par un guillemet, sans guillemet a la fin ; le reste est un nombre, `true` ou `false`.
//! `effets` ne s'ecrit pas : le jeu n'a pas a le savoir. `quoi` est un objet plat dont `k` dit le genre : {"k":"passer","point":2} devient `convoi	passer	point=2`.
use crate::Refus;
use serde_json::{Map, Number, Value};

const LIGNE_MAX: usize = 4096;

fn faux(pourquoi: &str) -> Refus {
    Refus::nouveau("ligne.fausse", pourquoi)
}

fn cle(c: &str) -> bool {
    !c.is_empty() && c.len() <= 64 && c.bytes().all(|o| o.is_ascii_alphanumeric() || matches!(o, b'_' | b'.' | b':' | b'-'))
}

pub fn ecrire_ligne(module: &str, quoi: &Value) -> Result<String, Refus> {
    let o = quoi.as_object().ok_or_else(|| faux("un objet est attendu"))?;
    let k = o.get("k").and_then(Value::as_str).ok_or_else(|| faux("il manque « k »"))?;
    if !cle(module) || !cle(k) {
        return Err(faux("nom impossible"));
    }
    let mut l = format!("{module}\t{k}");
    for (c, v) in o.iter().filter(|(c, _)| *c != "k" && *c != "effets") {
        if !cle(c) {
            return Err(faux("clé impossible"));
        }
        l.push('\t');
        l.push_str(c);
        l.push('=');
        match v {
            Value::Bool(b) => l.push_str(if *b { "true" } else { "false" }),
            Value::Number(n) => l.push_str(&n.to_string()),
            Value::String(t) => {
                l.push('"');
                t.chars().for_each(|c| match c {
                    '\\' => l.push_str("\\\\"),
                    '\t' => l.push_str("\\t"),
                    '\n' => l.push_str("\\n"),
                    '\r' => l.push_str("\\r"),
                    c => l.push(c),
                });
            }
            _ => return Err(faux("le jeu ne lit que des objets plats")),
        }
    }
    if l.len() > LIGNE_MAX || l.contains('\0') { Err(faux("ligne trop longue")) } else { Ok(l) }
}

pub fn lire_ligne(l: &str) -> Result<(String, Value), Refus> {
    if l.len() > LIGNE_MAX {
        return Err(faux("ligne trop longue"));
    }
    let mut m = l.split('\t');
    let (module, k) = (m.next().unwrap_or(""), m.next().unwrap_or(""));
    if !cle(module) || !cle(k) {
        return Err(faux("nom impossible"));
    }
    let mut o = Map::from_iter([("k".to_owned(), k.into())]);
    for champ in m {
        let (c, v) = champ.split_once('=').ok_or_else(|| faux("il manque « = »"))?;
        let v = match v {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            _ => match v.strip_prefix('"') {
                Some(t) => Value::String(texte(t)?),
                None => Value::Number(v.parse::<Number>().map_err(|_| faux("valeur illisible"))?),
            },
        };
        if !cle(c) || o.insert(c.to_owned(), v).is_some() {
            return Err(faux("clé impossible ou en double"));
        }
    }
    Ok((module.to_owned(), Value::Object(o)))
}

fn texte(t: &str) -> Result<String, Refus> {
    let (mut r, mut c) = (String::with_capacity(t.len()), t.chars());
    while let Some(x) = c.next() {
        r.push(match x {
            '\\' => match c.next() {
                Some('\\') => '\\',
                Some('t') => '\t',
                Some('n') => '\n',
                Some('r') => '\r',
                _ => return Err(faux("échappement inconnu")),
            },
            x => x,
        });
    }
    Ok(r)
}
