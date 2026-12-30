// SPDX-License-Identifier: GPL-3.0-or-later
//! Des identites de taille fixe, ecrites en hexadecimal minuscule partout (fichiers, reseau, journal).
use crate::Refus;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fmt, str::FromStr};

macro_rules! octets_fixes {
    ($(#[$m:meta])* $nom:ident, $n:literal) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $nom(pub [u8; $n]);

        impl fmt::Display for $nom {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.iter().try_for_each(|o| write!(f, "{o:02x}"))
            }
        }
        impl fmt::Debug for $nom {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}:{:02x}{:02x}{:02x}{:02x}", stringify!($nom), self.0[0], self.0[1], self.0[2], self.0[3])
            }
        }
        impl FromStr for $nom {
            type Err = Refus;
            fn from_str(t: &str) -> Result<Self, Refus> {
                let faux = || Refus::nouveau("identite.fausse", "Identité mal écrite.");
                let chiffre = |c: u8| match c { b'0'..=b'9' => Some(c - b'0'), b'a'..=b'f' => Some(c - b'a' + 10), _ => None };
                let b = t.as_bytes();
                if b.len() != 2 * $n { return Err(faux()); }
                let mut o = [0; $n];
                for (i, c) in b.chunks_exact(2).enumerate() {
                    o[i] = chiffre(c[0]).ok_or_else(faux)? << 4 | chiffre(c[1]).ok_or_else(faux)?;
                }
                Ok(Self(o))
            }
        }
        impl Serialize for $nom {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.collect_str(self) }
        }
        impl<'d> Deserialize<'d> for $nom {
            fn deserialize<D: Deserializer<'d>>(d: D) -> Result<Self, D::Error> {
                String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}

octets_fixes!(
    /// Tiree au hasard : une intention, une campagne, une session, un objet unique.
    Id, 16);
octets_fixes!(
    /// Un joueur : la cle publique de son installation, prouvee par le transport. Jamais son nom ni son apparence.
    JoueurId, 32);
octets_fixes!(
    /// Le contenu exact d'un fichier, d'un mod ou d'un etat (BLAKE3).
    Empreinte, 32);

impl Id {
    pub fn tire() -> Self {
        let mut o = [0; 16];
        getrandom::fill(&mut o).expect("le hasard de Windows");
        Self(o)
    }
}

impl Empreinte {
    pub fn de(octets: &[u8]) -> Self {
        Self(*blake3::hash(octets).as_bytes())
    }
}

/// « 1.2.0 », rien d'autre.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Version(pub u32, pub u32, pub u32);

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

impl FromStr for Version {
    type Err = Refus;
    fn from_str(t: &str) -> Result<Self, Refus> {
        let faux = || Refus::nouveau("version.fausse", format!("Version mal écrite : {}.", t.chars().take(32).collect::<String>()));
        let v: Vec<u32> = t.split('.').map(|m| if m.is_empty() || !m.bytes().all(|c| c.is_ascii_digit()) { None } else { m.parse().ok() })
            .collect::<Option<_>>().ok_or_else(faux)?;
        let [a, b, c] = v[..] else { return Err(faux()) };
        Ok(Self(a, b, c))
    }
}

impl Serialize for Version {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.collect_str(self) }
}

impl<'d> Deserialize<'d> for Version {
    fn deserialize<D: Deserializer<'d>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}
