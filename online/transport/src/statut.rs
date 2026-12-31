// SPDX-License-Identifier: GPL-3.0-or-later
//! Ce que le joueur lit, en mots simples, en francais et en anglais.

#[derive(Clone, Debug, PartialEq)]
pub enum Statut {
    Coupe,
    InternetFerme,
    Ouvre,
    Hote { joueurs: u32 },
    Rejoint,
    /// L'hote n'a pas encore dit oui.
    Attend,
    Dedans { place: u32, joueurs: u32 },
    Reconnexion,
    CodeMalEcrit,
    CodeRefuse,
    Pleine,
    AutreVersion,
    Introuvable,
    HoteParti,
    Perdu,
    JeuMuet,
    /// La raison d'un refus : deja ecrite pour le joueur, en francais seulement.
    Refuse(String),
    Panne(String),
}

impl Statut {
    pub fn texte(&self, anglais: bool) -> String {
        use Statut::*;
        let (fr, en) = match self {
            Coupe => ("Jeu en ligne coupé.".into(), "Online play is off.".into()),
            InternetFerme => (
                "Le jeu en ligne par internet n'est pas encore ouvert. Rien n'est sorti de ce PC.".into(),
                "Online play over the internet is not open yet. Nothing left this PC.".into(),
            ),
            Ouvre => ("J'ouvre la partie...".into(), "Opening the game...".into()),
            Hote { joueurs } => (
                format!("Partie ouverte : {joueurs} joueur(s) sur 4. Donne le code à tes amis."),
                format!("Game open: {joueurs} of 4 player(s). Give the code to your friends."),
            ),
            Rejoint => ("Je rejoins la partie...".into(), "Joining the game...".into()),
            Attend => ("J'attends que l'hôte te dise oui...".into(), "Waiting for the host to say yes...".into()),
            Dedans { place, joueurs } => (
                format!("Dans la partie : tu es le joueur {}, vous êtes {joueurs} sur 4.", place + 1),
                format!("In the game: you are player {}, {joueurs} of 4 here.", place + 1),
            ),
            Reconnexion => (
                "Liaison coupée : je me reconnecte tout seul. Si le jeu de l'hôte s'est arrêté, la partie reprend dès qu'il revient.".into(),
                "Connection dropped: reconnecting on its own. If the host's game stopped, play resumes as soon as they are back.".into(),
            ),
            CodeMalEcrit => ("Ce code est incomplet ou mal recopié. Recopie-le en entier.".into(), "This code is incomplete or mistyped. Copy all of it again.".into()),
            CodeRefuse => ("L'hôte ne reconnaît pas ce code. Demande-lui le code du jour.".into(), "The host does not know this code. Ask for the current one.".into()),
            Pleine => ("La partie est pleine : 4 joueurs au plus.".into(), "The game is full: 4 players at most.".into()),
            AutreVersion => (
                "Vos deux HNH n'ont pas la même version. Mettez vos deux launchers à jour, puis réessayez.".into(),
                "You and the host run different HNH versions. Update both launchers, then try again.".into(),
            ),
            Introuvable => ("Je ne trouve pas l'hôte. Vérifie que sa partie est ouverte.".into(), "The host cannot be found. Check that the game is still open.".into()),
            HoteParti => ("L'hôte a fermé la partie.".into(), "The host closed the game.".into()),
            Perdu => ("La liaison avec l'hôte est perdue.".into(), "The connection to the host is lost.".into()),
            JeuMuet => (
                "Le jeu ne répondait plus : j'ai fermé la partie en ligne.".into(),
                "The game stopped responding: online play was closed.".into(),
            ),
            Refuse(m) => (m.clone(), m.clone()),
            Panne(m) => (format!("Le réseau ne s'est pas ouvert : {m}"), format!("The network did not open: {m}")),
        };
        if anglais { en } else { fr }
    }
}
