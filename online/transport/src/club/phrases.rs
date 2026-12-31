// SPDX-License-Identifier: GPL-3.0-or-later
//! Ce que le Club dit au joueur, dans les deux langues : ce qui se passe, puis quoi faire. Le code sert à l'écran, jamais au joueur.

pub struct Phrase {
    pub code: &'static str,
    fr: &'static str,
    en: &'static str,
}

impl Phrase {
    pub fn mots(&self, nom: &str) -> (String, String) {
        (self.fr.replace("{nom}", nom), self.en.replace("{nom}", nom))
    }
}

macro_rules! phrases {
    ($($nom:ident $code:literal $fr:literal $en:literal)*) => { $(pub const $nom: Phrase = Phrase { code: $code, fr: $fr, en: $en };)* };
}

phrases! {
    PREPARE "prepare" "Ta partie s'ouvre. {nom} sera invité dès qu'elle est prête." "Your session is opening. {nom} will be invited as soon as it is ready."
    PAS_OUVERTE "ouverte" "Ta partie ne s'est pas ouverte : {nom} n'a pas reçu l'invitation." "Your session did not open: {nom} did not get the invitation."
    ENVOI "envoi" "J'envoie l'invitation à {nom}." "Sending the invitation to {nom}."
    ENVOYEE "envoyee" "Invitation envoyée à {nom}. En attente de sa réponse." "Invitation sent to {nom}. Waiting for an answer."
    ANNULEE "annulee" "Invitation annulée. Tu peux inviter {nom} de nouveau." "Invitation cancelled. You can invite {nom} again."
    ARRIVE "arrive" "{nom} arrive." "{nom} is on the way."
    REFUSEE "refusee" "{nom} ne vient pas cette fois." "{nom} can't come this time."
    INVITE "invite" "{nom} t'invite dans sa partie." "{nom} invites you to their session."
    J_ARRIVE "rejoint" "Tu rejoins {nom}." "You are joining {nom}."
    EXPIREE_RECUE "expiree" "L'invitation de {nom} a expiré. Demande-lui de t'inviter de nouveau." "The invitation from {nom} has expired. Ask them to invite you again."
    EXPIREE_ENVOYEE "expiree" "{nom} n'a pas répondu. Tu peux l'inviter de nouveau." "{nom} did not answer. You can invite them again."
    PARTIE_FINIE "fermee" "La partie de {nom} est terminée." "{nom}'s session is over."
    MA_FINIE "fermee" "Ta partie est terminée : cette invitation ne vaut plus." "Your session is over: this invitation is no longer valid."
    PARTI "parti" "{nom} ne répond plus. Réessaie quand son launcher est ouvert." "{nom} is not answering. Try again when their launcher is open."
    ABSENT "absent" "{nom} est absent. Réessaie quand son launcher est ouvert." "{nom} is away. Try again when their launcher is open."
    PLEINE "pleine" "La partie de {nom} est pleine. Attends qu'une place se libère." "{nom}'s session is full. Wait for a free spot."
    MA_PLEINE "pleine" "Ta partie est pleine. Attends qu'une place se libère." "Your session is full. Wait for a free spot."
    VERSION "version" "{nom} et toi n'avez pas la même version de HNH. Mettez vos deux launchers à jour." "{nom} and you have different versions of HNH. Update both launchers."
    PAS_AMI "ami" "Ajoute d'abord ce joueur en ami." "Add this player as a friend first."
    INVISIBLE "invisible" "Tu apparais absent. Redeviens visible d'abord." "You appear away. Become visible first."
    DEJA_LA "deja" "{nom} est déjà dans ta partie." "{nom} is already in your session."
    DEJA_ENSEMBLE "deja" "Tu es déjà avec {nom}." "You are already with {nom}."
    HOTE_SEUL "hote" "Seul l'hôte peut inviter. Demande-lui d'inviter {nom}." "Only the host can invite. Ask them to invite {nom}."
    PAS_L_HOTE "hote" "{nom} joue dans la partie d'un autre. Demande à son hôte de t'inviter." "{nom} is playing in someone else's session. Ask its host to invite you."
    PAS_DE_PARTIE "aucune" "{nom} n'a pas de partie ouverte. Invite {nom} dans la tienne." "{nom} has no open session. Invite {nom} to yours."
    SUR_INVITATION "invitation" "La partie de {nom} est sur invitation. Demande-lui de t'inviter." "{nom}'s session is by invitation. Ask them to invite you."
    HORS_LIGNE "hors_ligne" "Le HNH Club n'est pas connecté. Vérifie ta connexion Internet, puis réessaie." "HNH Club is not connected. Check your Internet connection, then try again."
    LAUNCHER_FERME "ferme" "Le launcher est fermé. Ouvre-le pour voir tes amis." "The launcher is closed. Open it to see your friends."
    LAUNCHER_MUET "muet" "Le launcher n'a pas répondu. Réessaie." "The launcher did not answer. Try again."
    TROP_TARD "expiree" "La partie avec {nom} ne s'est pas ouverte à temps. Recommence." "The session with {nom} did not open in time. Try again."
    IDENTIFIANT "identifiant" "Cet identifiant est incomplet. Copie-le en entier." "This ID is incomplete. Copy all of it."
    MOI "moi" "C'est ton propre identifiant. Colle celui de ton ami." "This is your own ID. Paste your friend's."
    BLOQUE "bloque" "Ce joueur est bloqué. Débloque-le dans la page « Amis » du launcher." "This player is blocked. Unblock them in the launcher's Friends page."
    JEU_PAS_PRET "chemin" "Ton jeu n'a pas pu préparer la partie en ligne. Ferme-le. Recommence depuis le HNH Club du launcher." "Your game could not get the session ready. Close it. Try again from HNH Club in the launcher."
    PANNE "panne" "Le HNH Club n'a pas pu enregistrer ta demande. Réessaie." "HNH Club could not save your request. Try again."
    INCONNUE "inconnue" "Le HNH Club n'a pas compris cette demande. Mets le launcher à jour." "HNH Club did not understand this request. Update the launcher."
}

/// Pourquoi un ami a dit non.
pub fn du_motif(motif: &str) -> &'static Phrase {
    match motif {
        "version" => &VERSION,
        "pleine" => &PLEINE,
        "hote" => &PAS_L_HOTE,
        "invitation" => &SUR_INVITATION,
        "fermee" => &PAS_DE_PARTIE,
        _ => &PARTI,
    }
}
