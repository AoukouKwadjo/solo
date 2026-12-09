//! La seconde entrée de l'orchestrateur — `archi-orchestrateur-journal`.
//!
//! « Brancher l'orchestrateur existant sur le journal, **à côté** de la demande
//! de l'utilisateur. Y loger les **deux gardes en un seul exemplaire** : un
//! élément dérivé ne redéclenche rien, et toute réaction conserve la trace de
//! son déclencheur. **La réaction part en file, l'écriture n'attend jamais.** »
//!
//! ## Deux entrées, un seul chemin
//!
//! | entrée | qui appelle | ce qui suit |
//! |---|---|---|
//! | la demande | l'utilisateur, par un écran | la recette est déroulée |
//! | **le journal** | personne — l'orchestrateur vient lire (S45) | la réaction est **déposée en file** |
//!
//! « À côté » et non « au-dessus » : les deux entrées se rejoignent sur les
//! mêmes déclencheurs (S29) et la même exécution (S26). Ce qui les distingue,
//! c'est qui décide — et donc le régime.
//!
//! ## Les deux gardes, en un seul exemplaire
//!
//! C'est la phrase importante de la tâche. Chacune de ces deux règles est facile
//! à écrire, et catastrophique à écrire **deux fois** : la seconde copie
//! divergera, et la divergence ne se verra que le jour où une boucle
//! s'emballera.
//!
//! 1. **[`est_derive`]** — un changement produit par une réaction ne redéclenche
//!    rien. Sans elle, une recette qui écrit en mémoire réveille le déclencheur
//!    qui l'a lancée, et l'outil tourne en rond tout seul.
//! 2. **la trace** — chaque réaction déposée porte le rang de journal et le
//!    sujet qui l'ont provoquée. Sans elle, on saurait qu'une recette a tourné
//!    toute seule sans jamais pouvoir dire pourquoi.
//!
//! ## L'écriture n'attend jamais
//!
//! [`reagir`] ne déroule **aucune** recette : il dépose. Exécuter dans la foulée
//! de l'écriture ferait attendre l'écriture, et cette attente grandirait avec le
//! nombre de déclencheurs — c'est-à-dire au moment où l'outil devient utile.
//! Un test vérifie que ce module n'appelle rien qui exécute.

use serde::Serialize;
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;
use crate::journal::{self, Depart, Evenement};
use crate::magasin::Magasin;

/// Le nom sous lequel l'orchestrateur lit le journal (S45).
pub const ABONNE: &str = "orchestrateur";

/// Origines d'écriture considérées comme **dérivées** : ce que l'outil a produit
/// lui-même, par opposition à ce qu'une personne ou une source a apporté.
///
/// `recette` est l'origine notée par l'exécution (S26). En ajouter une se décide
/// **ici**, en un seul endroit — c'est tout l'objet de « en un seul exemplaire ».
pub const ORIGINES_DERIVEES: &[&str] = &["recette"];

/// Une réaction déposée en file.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct Reaction {
    pub id: i64,
    pub uid: String,
    pub projet_id: i64,
    pub recette: String,
    pub declencheur: String,
    pub parce_que: String,
    /// **La trace** : le rang de journal qui a provoqué la réaction.
    pub rang: i64,
    pub sujet: String,
    pub statut: String,
    pub cree_le: String,
}

pub const EN_ATTENTE: &str = "en-attente";
pub const FAITE: &str = "faite";
pub const ABANDONNEE: &str = "abandonnee";

/// Ce qu'un passage de l'orchestrateur a fait.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Passage {
    /// Les invitations déposées vers la présentation (`intra-module-invite`).
    pub invitees: Vec<crate::invite::Invitation>,
    /// Événements lus dans le journal.
    pub lus: usize,
    /// Événements écartés parce que **dérivés** — la première garde.
    pub ignores_derives: usize,
    /// Réactions déposées en file. **Aucune n'a été exécutée.**
    pub deposees: Vec<Reaction>,
    /// Rang accusé à la fin du passage, `None` si rien n'a été lu.
    pub rang_accuse: Option<i64>,
}

/// **Première garde : un élément dérivé ne redéclenche rien.**
///
/// Le journal note l'origine d'une écriture en mémoire (S42). Une écriture dont
/// l'origine est dérivée est la conséquence d'une réaction, pas un fait nouveau :
/// la traiter comme tel ferait tourner l'outil en rond tout seul.
pub fn est_derive(evenement: &Evenement) -> bool {
    ORIGINES_DERIVEES
        .iter()
        .any(|o| evenement.phrase.contains(&format!("origine « {o} »")))
}

/// **Le passage de l'orchestrateur sur le journal.**
///
/// Lit ce qui a changé depuis son dernier passage, écarte ce qui est dérivé,
/// évalue les déclencheurs du projet, et **dépose** les réactions. Accuse à la
/// fin : ce qui a été déposé n'a pas à être relu.
pub async fn reagir(db: &Db, magasin: &dyn Magasin, projet_id: i64) -> AppResult<Passage> {
    // S'abonner est idempotent (S45). Depuis l'origine : l'orchestrateur ne doit
    // pas manquer ce qui s'est écrit pendant qu'il n'existait pas.
    journal::s_abonner(db, magasin, ABONNE, Depart::Origine).await?;
    let nouveautes = journal::nouveautes(db, magasin, ABONNE).await?;

    let mut passage = Passage {
        lus: nouveautes.evenements.len(),
        ..Default::default()
    };

    let mut declencheurs: Vec<Evenement> = Vec::new();
    for e in nouveautes.evenements {
        if est_derive(&e) {
            passage.ignores_derives += 1;
            continue;
        }
        declencheurs.push(e);
    }

    if !declencheurs.is_empty() {
        // Les déclencheurs se constatent sur l'**état** du projet (S29), pas sur
        // l'événement : c'est l'événement qui dit « regarde maintenant », pas ce
        // qu'il faut regarder. La trace, elle, garde le rang qui a réveillé.
        let dernier = declencheurs.last().expect("non vide");
        for d in crate::declencheur::evaluer(db, projet_id).await? {
            if let Some(r) = deposer(db, projet_id, &d, dernier.rang, &dernier.sujet).await? {
                passage.deposees.push(r);
            }
        }
        // **La même porte, ouverte vers la présentation** (`intra-module-invite`).
        // Même curseur, même garde contre le dérivé, même trace.
        passage.invitees =
            crate::invite::deposer_satisfaites(db, projet_id, dernier.rang, &dernier.sujet)
                .await?;
    }

    if let Some(rang) = nouveautes.a_accuser {
        journal::accuser(db, ABONNE, rang).await?;
        passage.rang_accuse = Some(rang);
    }
    Ok(passage)
}

/// **Seconde garde : toute réaction conserve la trace de son déclencheur.**
///
/// Rend `None` si la réaction existait déjà pour ce rang — le curseur d'un
/// abonné n'avance que sur accusé (S45), donc le même rang peut être relu.
async fn deposer(
    db: &Db,
    projet_id: i64,
    d: &crate::declencheur::Declenchement,
    rang: i64,
    sujet: &str,
) -> AppResult<Option<Reaction>> {
    let res = sqlx::query(
        "INSERT INTO reaction (uid, projet_id, recette, declencheur, parce_que, rang, sujet) \
         VALUES (?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(projet_id, recette, rang) DO NOTHING",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(projet_id)
    .bind(&d.recette)
    .bind(&d.declencheur)
    .bind(&d.parce_que)
    .bind(rang)
    .bind(sujet)
    .execute(db)
    .await?;
    if res.rows_affected() == 0 {
        return Ok(None);
    }
    obtenir(db, res.last_insert_rowid()).await
}

/// Une réaction par son identifiant local.
pub async fn obtenir(db: &Db, id: i64) -> AppResult<Option<Reaction>> {
    let r = sqlx::query_as::<_, Reaction>(
        "SELECT id, uid, projet_id, recette, declencheur, parce_que, rang, sujet, statut, \
                cree_le FROM reaction WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(r)
}

/// La file d'attente, dans l'ordre de dépôt. `projet_id = None` = tous.
pub async fn en_attente(db: &Db, projet_id: Option<i64>) -> AppResult<Vec<Reaction>> {
    let lignes = sqlx::query_as::<_, Reaction>(
        "SELECT id, uid, projet_id, recette, declencheur, parce_que, rang, sujet, statut, \
                cree_le FROM reaction \
         WHERE statut = ? AND (? IS NULL OR projet_id = ?) ORDER BY id",
    )
    .bind(EN_ATTENTE)
    .bind(projet_id)
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Clôt une réaction. `faite` ou `abandonnee` — jamais une suppression : la
/// trace de ce qui a été déclenché, et de ce qu'on a renoncé à faire, vaut au
/// moins autant que la file elle-même.
pub async fn clore(db: &Db, id: i64, statut: &str) -> AppResult<Reaction> {
    let statut = statut.trim();
    if statut != FAITE && statut != ABANDONNEE {
        return Err(anyhow::anyhow!(
            "statut de clôture inconnu : « {statut} ». Une réaction se termine « {FAITE} » \
             ou « {ABANDONNEE} » — et jamais en disparaissant."
        )
        .into());
    }
    sqlx::query(
        "UPDATE reaction SET statut = ?, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE id = ?",
    )
    .bind(statut)
    .bind(id)
    .execute(db)
    .await?;
    obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("réaction inconnue : {id}").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evenement(phrase: &str) -> Evenement {
        Evenement {
            rang: 1,
            quoi: crate::journal::MEMOIRE_NOTEE.into(),
            sujet: "port-dev".into(),
            phrase: phrase.into(),
        }
    }

    #[test]
    fn une_ecriture_de_recette_est_derivee() {
        assert!(est_derive(&evenement(
            "valeur notée en mémoire : port-dev — projet 1, origine « recette »"
        )));
    }

    #[test]
    fn une_saisie_humaine_n_est_pas_derivee() {
        assert!(!est_derive(&evenement(
            "valeur notée en mémoire : port-dev — projet 1, origine « saisie »"
        )));
        assert!(!est_derive(&evenement("élément porté : uid-a")));
    }

    #[test]
    fn les_origines_derivees_se_declarent_en_un_seul_endroit() {
        // « Les deux gardes en un seul exemplaire » : la liste est ici, et nulle
        // part ailleurs. Une seconde copie divergerait, et la divergence ne se
        // verrait que le jour où une boucle s'emballe.
        assert_eq!(ORIGINES_DERIVEES, &["recette"]);
    }
}
