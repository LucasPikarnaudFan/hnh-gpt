// SPDX-License-Identifier: GPL-3.0-or-later
//! Le registre commun. Un joueur envoie une INTENTION a l'hote ; l'hote la juge une seule fois et en tire des FAITS numerotes ;
//! tout le monde applique les memes faits dans le meme ordre. L'etat d'un instant s'envoie en entier (arrivee, reprise, changement d'hote).
use crate::{Empreinte, Id, JoueurId, NUMERO_MAX, PROTOCOLE, Participant, Refus, Role};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};

const INTENTION_MAX: usize = 4096;
const FAITS_MAX: usize = 64;
const EFFETS_MAX: usize = 16;
const JOURNAL: usize = 4096;
const VUS: usize = 8192;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Intention {
    /// Tiree par celui qui demande, la meme a chaque renvoi : une intention n'agit jamais deux fois.
    pub id: Id,
    pub module: String,
    pub quoi: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fait {
    /// Une epoque par hote : un ancien hote ne se fait plus entendre.
    pub epoque: u64,
    /// Sans trou, et ne repart jamais de zero, meme quand l'hote change.
    pub seq: u64,
    /// L'heure de l'hote.
    pub ms: u64,
    pub par: Option<JoueurId>,
    pub cause: Option<Id>,
    pub module: String,
    pub quoi: Value,
}

impl Fait {
    /// Ce que ce fait change dans d'AUTRES modules (la recompense d'une mission dans la campagne) : `quoi.effets`, une liste de {"module": ..., "k": ...}.
    /// Dans le meme fait, donc jamais l'un sans l'autre, ni deux fois.
    pub fn effets(&self) -> Result<Vec<(&str, &Value)>, Refus> {
        let faux = || Refus::nouveau("effet.faux", "Effet mal écrit.");
        let Some(l) = self.quoi.get("effets") else { return Ok(Vec::new()) };
        let l = l.as_array().filter(|l| l.len() <= EFFETS_MAX).ok_or_else(faux)?;
        l.iter().map(|e| e.get("module").and_then(Value::as_str).filter(|m| *m != self.module).map(|m| (m, e)).ok_or_else(faux)).collect()
    }

    /// `quoi.enregistrer`, un motif : ce fait est un point de reprise, l'hote enregistre la campagne juste apres.
    pub fn enregistrer(&self) -> Option<&str> {
        self.quoi.get("enregistrer").and_then(Value::as_str)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "r", rename_all = "snake_case")]
pub enum Reponse {
    Accepte { id: Id, premier: u64, dernier: u64 },
    /// Deja jugee : ses faits portent ces numeros, rien de plus n'a eu lieu.
    DejaFait { id: Id, premier: u64, dernier: u64 },
    Refuse { id: Id, refus: Refus },
}

/// Ce que l'hote sait au moment de juger.
pub struct Contexte<'a> {
    pub maintenant_ms: u64,
    pub participants: &'a [Participant],
    /// L'hote de maintenant. Apres une releve, il n'a pas la place 0.
    pub hote: JoueurId,
}

impl Contexte<'_> {
    pub fn qui(&self, id: &JoueurId) -> Option<&Participant> {
        self.participants.iter().find(|p| p.id == *id)
    }

    /// Sans role, on voit et on se deplace, c'est tout. L'hote d'une partie libre garde la main.
    pub fn agit(&self, p: &Participant) -> bool {
        p.role != Role::Inconnu || p.id == self.hote
    }

    /// A demander par chaque module avant ce qui engage les autres.
    pub fn agir(&self, p: &Participant) -> Result<(), Refus> {
        if self.agit(p) { Ok(()) } else { Err(Refus::nouveau("role.aucun", "L'hôte ne t'a pas encore donné de rôle : tu peux te déplacer, pas toucher.")) }
    }
}

/// Une partie de l'etat commun : campagne, mission, monde, defi d'un mod...
pub trait Module: Send {
    /// Unique dans le registre. Un mod : « mod:<son id> ».
    fn nom(&self) -> &str;
    /// La forme de l'etat enregistre.
    fn version(&self) -> u32;
    /// Chez l'hote seul : les faits qui decoulent de cette intention, ou pourquoi non. Ne change rien.
    fn juger(&self, ctx: &Contexte, de: &Participant, quoi: &Value) -> Result<Vec<Value>, Refus>;
    /// Chez l'hote seul, plusieurs fois par seconde : les delais, les absents.
    fn battre(&self, _ctx: &Contexte) -> Vec<Value> {
        Vec::new()
    }
    /// Chez tous, pareil partout : rien d'autre que l'etat et le fait. Reussit toujours sur ce que `juger` ou `battre` vient de rendre.
    fn appliquer(&mut self, fait: &Fait) -> Result<(), Refus>;
    /// Chez l'hote : un fait du module `source` peut-il changer ceci ici ? Par defaut, non. Ne change rien.
    fn verifier_effet(&self, source: &str, _effet: &Value) -> Result<(), Refus> {
        Err(Refus::nouveau("effet.refuse", format!("« {source} » ne peut rien changer dans « {} ».", self.nom())))
    }
    /// Chez tous, dans le meme fait. Reussit toujours sur ce que `verifier_effet` vient d'accepter.
    fn appliquer_effet(&mut self, fait: &Fait, _effet: &Value) -> Result<(), Refus> {
        Err(Refus::nouveau("effet.refuse", format!("« {} » ne peut rien changer dans « {} ».", fait.module, self.nom())))
    }
    /// Le meme etat rend toujours la meme valeur.
    fn instantane(&self) -> Value;
    /// Redit cet etat au jeu qui arrive : des faits plats, un par element, avec les memes `k` et les memes cles que les vrais faits.
    /// Pour l'affichage seul ; ne passe jamais par `appliquer`.
    fn montrer(&self) -> Vec<Value> {
        Vec::new()
    }
    /// `Null` : l'etat neuf. Un refus ne change rien.
    fn restaurer(&mut self, version: u32, etat: &Value) -> Result<(), Refus>;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EtatModule {
    pub version: u32,
    pub etat: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instantane {
    pub protocole: u32,
    pub epoque: u64,
    pub seq: u64,
    pub modules: BTreeMap<String, EtatModule>,
    pub vus: Vec<(Id, u64, u64)>,
}

/// Ce qu'un fait recu est devenu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suite {
    Applique,
    /// Deja la, ou dit par un ancien hote.
    Vieux,
    /// Il en manque : demander la suite a partir de ce numero.
    Trou { attendu: u64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rattrapage {
    Faits(Vec<Fait>),
    Etat(Instantane),
}

#[derive(Default)]
pub struct Registre {
    epoque: u64,
    seq: u64,
    modules: BTreeMap<String, Box<dyn Module>>,
    vus: BTreeMap<Id, (u64, u64)>,
    ordre: VecDeque<Id>,
    journal: VecDeque<Fait>,
}

impl Registre {
    pub fn nouveau(modules: Vec<Box<dyn Module>>) -> Self {
        Self { modules: modules.into_iter().map(|m| (m.nom().to_owned(), m)).collect(), ..Self::default() }
    }

    pub fn epoque(&self) -> u64 {
        self.epoque
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    pub fn module(&self, nom: &str) -> Option<&dyn Module> {
        self.modules.get(nom).map(|m| &**m)
    }

    /// Tout l'etat redit au jeu, module par module, dans un ordre toujours le meme.
    pub fn montrer(&self) -> Vec<(&str, Value)> {
        self.modules.iter().flat_map(|(n, m)| m.montrer().into_iter().map(move |q| (n.as_str(), q))).collect()
    }

    /// Ce PC devient l'hote. Les autres repartent de son instantane.
    pub fn ouvrir_epoque(&mut self, epoque: u64) -> Result<(), Refus> {
        if epoque <= self.epoque {
            return Err(Refus::nouveau("epoque.vieille", "Un autre hôte a déjà pris la suite."));
        }
        self.epoque = epoque;
        self.journal.clear();
        Ok(())
    }

    /// Chez l'hote : juge une intention. Les faits rendus partent a tous, dans cet ordre.
    pub fn proposer(&mut self, ctx: &Contexte, de: &JoueurId, i: Intention) -> (Reponse, Vec<Fait>) {
        let id = i.id;
        if let Some(&(premier, dernier)) = self.vus.get(&id) {
            return (Reponse::DejaFait { id, premier, dernier }, Vec::new());
        }
        let juge = (|| {
            let qui = ctx.qui(de).ok_or_else(|| Refus::nouveau("joueur.inconnu", "Ce joueur n'est pas dans la partie."))?;
            if i.quoi.to_string().len() > INTENTION_MAX {
                return Err(Refus::nouveau("intention.lourde", "Demande trop longue."));
            }
            let m = self.modules.get(&i.module).ok_or_else(|| Refus::nouveau("module.absent", format!("« {} » n'est pas dans cette partie.", i.module)))?;
            let faits = m.juger(ctx, qui, &i.quoi)?;
            if faits.len() > FAITS_MAX {
                return Err(Refus::nouveau("intention.large", "Cette demande change trop de choses d'un coup."));
            }
            Ok(faits)
        })();
        match juge.and_then(|f| self.ecrire(ctx.maintenant_ms, Some(*de), Some(id), &i.module, f)) {
            Ok(faits) => {
                let premier = self.seq + 1 - faits.len() as u64;
                self.retenir(id, premier, self.seq);
                (Reponse::Accepte { id, premier, dernier: self.seq }, faits)
            }
            Err(refus) => (Reponse::Refuse { id, refus }, Vec::new()),
        }
    }

    /// Chez l'hote, plusieurs fois par seconde. Un module en panne n'arrete pas les autres : tous battent, puis sa panne se dit. Ce qui a ete applique
    /// se retrouve alors par `rattraper`.
    pub fn battre(&mut self, ctx: &Contexte) -> Result<Vec<Fait>, Refus> {
        let dus: Vec<_> = self.modules.iter().map(|(n, m)| (n.clone(), m.battre(ctx))).filter(|(_, f)| !f.is_empty()).collect();
        let (mut tous, mut panne) = (Vec::new(), None);
        for (nom, faits) in dus {
            match self.ecrire(ctx.maintenant_ms, None, None, &nom, faits) {
                Ok(faits) => tous.extend(faits),
                Err(refus) => panne = panne.or(Some(refus)),
            }
        }
        panne.map_or(Ok(tous), Err)
    }

    fn ecrire(&mut self, ms: u64, par: Option<JoueurId>, cause: Option<Id>, module: &str, quois: Vec<Value>) -> Result<Vec<Fait>, Refus> {
        let faits: Vec<_> = (self.seq + 1..).zip(quois)
            .map(|(seq, quoi)| Fait { epoque: self.epoque, seq, ms, par, cause, module: module.to_owned(), quoi }).collect();
        for f in &faits {
            for (m, e) in f.effets()? {
                self.modules.get(m).ok_or_else(|| Refus::nouveau("module.absent", format!("« {m} » n'est pas dans cette partie.")))?.verifier_effet(module, e)?;
            }
        }
        faits.iter().try_for_each(|f| self.appliquer(f))?;
        Ok(faits)
    }

    fn appliquer(&mut self, f: &Fait) -> Result<(), Refus> {
        let absent = |m: &str| Refus::nouveau("module.absent", format!("« {m} » n'est pas dans cette partie."));
        self.modules.get_mut(&f.module).ok_or_else(|| absent(&f.module))?.appliquer(f)?;
        for (m, e) in f.effets()? {
            self.modules.get_mut(m).ok_or_else(|| absent(m))?.appliquer_effet(f, e)?;
        }
        self.seq = f.seq;
        if self.journal.len() == JOURNAL {
            self.journal.pop_front();
        }
        self.journal.push_back(f.clone());
        Ok(())
    }

    fn retenir(&mut self, id: Id, premier: u64, dernier: u64) {
        if self.vus.insert(id, (premier, dernier)).is_none() {
            self.ordre.push_back(id);
            if self.ordre.len() > VUS
                && let Some(vieux) = self.ordre.pop_front() {
                self.vus.remove(&vieux);
            }
        }
    }

    /// Chez les autres : un fait venu de l'hote. Un refus : l'etat ne suit plus, demander l'etat entier.
    pub fn recevoir(&mut self, f: Fait) -> Result<Suite, Refus> {
        if f.epoque < self.epoque || (f.epoque == self.epoque && f.seq <= self.seq) {
            return Ok(Suite::Vieux);
        }
        if f.epoque > self.epoque || f.seq > self.seq + 1 {
            return Ok(Suite::Trou { attendu: self.seq + 1 });
        }
        self.appliquer(&f)?;
        if let Some(id) = f.cause {
            let premier = self.vus.get(&id).map_or(f.seq, |v| v.0);
            self.retenir(id, premier, f.seq);
            self.vus.insert(id, (premier, f.seq));
        }
        Ok(Suite::Applique)
    }

    /// Chez l'hote : ce qui manque a quelqu'un qui en est a ce numero.
    pub fn rattraper(&self, epoque: u64, seq: u64) -> Rattrapage {
        let assez = self.journal.front().is_some_and(|f| f.seq <= seq.saturating_add(1));
        if epoque == self.epoque && seq <= self.seq && (assez || seq == self.seq) {
            Rattrapage::Faits(self.journal.iter().filter(|f| f.seq > seq).cloned().collect())
        } else {
            Rattrapage::Etat(self.instantane())
        }
    }

    pub fn instantane(&self) -> Instantane {
        Instantane {
            protocole: PROTOCOLE,
            epoque: self.epoque,
            seq: self.seq,
            modules: self.modules.iter().map(|(n, m)| (n.clone(), EtatModule { version: m.version(), etat: m.instantane() })).collect(),
            vus: self.ordre.iter().filter_map(|id| self.vus.get(id).map(|&(p, d)| (*id, p, d))).collect(),
        }
    }

    /// Tout ou rien. Un module d'ici absent de l'instantane repart a neuf ; un module de l'instantane absent d'ici : refus.
    pub fn restaurer(&mut self, i: &Instantane) -> Result<(), Refus> {
        if i.protocole != PROTOCOLE {
            return Err(Refus::nouveau("protocole", "Cette sauvegarde vient d'une autre version de HNH Online."));
        }
        if i.epoque.max(i.seq) >= NUMERO_MAX {
            return Err(Refus::nouveau("etat.numeros", "Cette sauvegarde porte des numéros impossibles."));
        }
        if let Some(n) = i.modules.keys().find(|n| !self.modules.contains_key(*n)) {
            return Err(Refus::nouveau("module.absent", format!("Il manque « {n} » pour reprendre cette partie.")));
        }
        let avant: Vec<_> = self.modules.iter().map(|(n, m)| (n.clone(), m.version(), m.instantane())).collect();
        let essai = self.modules.iter_mut().try_for_each(|(n, m)| match i.modules.get(n) {
            Some(e) => m.restaurer(e.version, &e.etat),
            None => m.restaurer(m.version(), &Value::Null),
        });
        if let Err(refus) = essai {
            for (n, v, e) in avant {
                if let Some(m) = self.modules.get_mut(&n) {
                    m.restaurer(v, &e)?;
                }
            }
            return Err(refus);
        }
        (self.epoque, self.seq) = (i.epoque, i.seq);
        self.vus = i.vus.iter().rev().take(VUS).map(|&(id, p, d)| (id, (p, d))).collect();
        self.ordre = i.vus.iter().skip(i.vus.len().saturating_sub(VUS)).map(|v| v.0).collect();
        self.journal.clear();
        Ok(())
    }

    /// La meme chez tous au meme numero ; sinon quelqu'un a diverge.
    pub fn empreinte(&self) -> Empreinte {
        let m: BTreeMap<_, _> = self.modules.iter().map(|(n, m)| (n, m.instantane())).collect();
        Empreinte::de(serde_json::to_string(&(self.seq, m)).expect("un etat s'ecrit toujours").as_bytes())
    }
}
