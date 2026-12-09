//! Ce que Solo sait déjà — la moitié « présent » de la comparaison
//! (tâche d'idéation `archi-recette`).
//!
//! Une recette énumère ce qu'elle exige ; la mémoire dit ce qui est connu. La
//! soustraction des deux **constate** un manque, sans qu'aucune compréhension
//! n'intervienne — c'est tout l'objet de la couche décision.
//!
//! ## Une valeur par (projet, concept)
//!
//! La mémoire n'est pas un journal. Deux valeurs pour la même question seraient
//! deux réponses sans arbitre, et il faudrait *comprendre* pour choisir. Écrire
//! remplace donc, et l'origine de la valeur est conservée à côté d'elle.
//!
//! ## Ce qui la remplit n'est pas encore là
//!
//! Le circuit des fournisseurs — magasin, adaptateur, question posée, calcul —
//! est la tâche suivante (`archi-arbitrage-table`). Ici, on lit, et on écrit
//! explicitement. C'est déjà assez pour que la comparaison soit vraie.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Une valeur connue, et d'où elle vient.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Valeur {
    pub id: i64,
    pub uid: String,
    pub projet_id: i64,
    pub concept: String,
    pub valeur: String,
    /// `saisie`, `magasin`, `calcul`, … Vocabulaire ouvert : la prochaine source
    /// inventée ne doit pas avoir à mentir sur son nom.
    pub origine: String,
    pub maj_le: String,
}

/// Écrit (ou remplace) ce que Solo sait d'un concept pour un projet.
///
/// Le concept doit être **déclaré** : une valeur rangée sous un code inventé
/// serait invisible à toutes les recettes, donc perdue au moment même où on
/// croit l'enregistrer.
pub async fn noter(
    db: &Db,
    projet_id: i64,
    concept: &str,
    valeur: &str,
    origine: &str,
) -> AppResult<()> {
    let concept = concept.trim();
    crate::concept::exiger(db, &[concept]).await?;
    if valeur.trim().is_empty() {
        // Sans cette garde, « présent mais vide » compterait comme présent, et
        // la comparaison cesserait de vouloir dire quelque chose.
        return Err(anyhow::anyhow!(
            "valeur vide pour « {concept} » : une absence se déclare en n'écrivant rien, \
             pas en écrivant du vide."
        )
        .into());
    }

    sqlx::query(
        "INSERT INTO memoire (uid, projet_id, concept, valeur, origine) VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT(projet_id, concept) DO UPDATE SET \
           valeur = excluded.valeur, origine = excluded.origine, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(projet_id)
    .bind(concept)
    .bind(valeur)
    .bind(origine)
    .execute(db)
    .await?;

    // Consigner le changement, pas comparer les états (`archi-sync-journal`).
    // La mémoire est **durable** (S41) : ce qui s'y écrit a vocation à voyager,
    // donc à laisser une trace reprenable. La valeur elle-même n'entre pas dans
    // le journal — elle vit dans la table, et le journal dit seulement qu'elle a
    // changé et d'où elle vient.
    crate::journal::consigner(
        db,
        crate::journal::MEMOIRE_NOTEE,
        concept,
        &format!("projet {projet_id}, origine « {origine} »"),
    )
    .await?;
    Ok(())
}

/// Lit une valeur connue. `None` = inconnue — jamais une valeur inventée.
pub async fn lire(db: &Db, projet_id: i64, concept: &str) -> AppResult<Option<String>> {
    let valeur: Option<String> =
        sqlx::query_scalar("SELECT valeur FROM memoire WHERE projet_id = ? AND concept = ?")
            .bind(projet_id)
            .bind(concept.trim())
            .fetch_optional(db)
            .await?;
    Ok(valeur)
}

/// Efface une valeur : la question redevient ouverte.
pub async fn oublier(db: &Db, projet_id: i64, concept: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM memoire WHERE projet_id = ? AND concept = ?")
        .bind(projet_id)
        .bind(concept.trim())
        .execute(db)
        .await?;
    Ok(())
}

/// Tout ce qui est connu d'un projet.
pub async fn lister(db: &Db, projet_id: i64) -> AppResult<Vec<Valeur>> {
    let lignes = sqlx::query_as::<_, Valeur>(
        "SELECT id, uid, projet_id, concept, valeur, origine, maj_le FROM memoire \
         WHERE projet_id = ? ORDER BY concept",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Les concepts connus d'un projet, pour la comparaison — une requête, pas N.
pub async fn concepts_connus(db: &Db, projet_id: i64) -> AppResult<Vec<String>> {
    let codes: Vec<String> =
        sqlx::query_scalar("SELECT concept FROM memoire WHERE projet_id = ?")
            .bind(projet_id)
            .fetch_all(db)
            .await?;
    Ok(codes)
}
