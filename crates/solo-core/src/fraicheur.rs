//! La mémoire vieillit — tâche d'idéation `archi-fraicheur`.
//!
//! « Faire déclarer à chaque concept sa propre durée de validité, et la faire
//! respecter par l'arbitrage : un ingrédient présent en mémoire mais **périmé
//! est traité exactement comme absent**. »
//!
//! ## Le défaut invisible
//!
//! L'Ishikawa `archi-derive-declarative` range « la mémoire vieillit » sous
//! *vieillissement*, avec un enfant : *« un résultat écrit n'est jamais
//! recalculé »*. C'est le pire genre de défaut — tout marche, les recettes sont
//! prêtes, les plans sont verts, et une valeur écrite il y a six mois pilote des
//! décisions d'aujourd'hui.
//!
//! ## Deux règles, aucune interprétation
//!
//! | règle | la valeur périme quand… |
//! |---|---|
//! | **durée** | elle a plus de N secondes |
//! | **relative** | un autre concept a été mis à jour **après** elle |
//!
//! La seconde est celle qui manquait : un script de lancement périme quand la
//! commande de lancement change, et aucune durée n'aurait su le dire.
//!
//! ## Présentée, pas subie
//!
//! Une valeur périmée **reste en mémoire**. Elle n'est ni effacée, ni
//! recalculée : elle est **signalée**. C'est ce que demande l'idéation — « pour
//! ne pas payer un calcul dont personne n'avait besoin » — et ça permet aussi de
//! montrer l'ancienne valeur à côté de l'avertissement, ce qu'une suppression
//! rendrait impossible.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// La règle de validité d'un concept.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Validite {
    pub id: i64,
    pub uid: String,
    pub concept: String,
    pub duree_secondes: Option<i64>,
    pub relative_a: Option<String>,
}

/// Ce qu'il faut fournir pour déclarer une validité.
#[derive(Debug, Clone, Deserialize)]
pub struct NouvelleValidite {
    pub concept: String,
    #[serde(default)]
    pub duree_secondes: Option<i64>,
    #[serde(default)]
    pub relative_a: Option<String>,
}

/// Déclare (ou corrige) la validité d'un concept.
///
/// Les deux concepts cités doivent être déclarés : une règle qui vise un code
/// inventé ne périmerait jamais rien, et personne ne s'en apercevrait.
pub async fn declarer(db: &Db, nouvelle: &NouvelleValidite) -> AppResult<Validite> {
    let concept = nouvelle.concept.trim();
    let mut vises = vec![concept];
    if let Some(autre) = nouvelle.relative_a.as_deref().map(str::trim) {
        vises.push(autre);
    }
    crate::concept::exiger(db, &vises).await?;

    if nouvelle.duree_secondes.is_none() && nouvelle.relative_a.is_none() {
        return Err(anyhow::anyhow!(
            "la validité de « {concept} » ne dit rien : donne une durée, ou le concept dont \
             la mise à jour la périme."
        )
        .into());
    }
    if let Some(d) = nouvelle.duree_secondes {
        if d <= 0 {
            return Err(anyhow::anyhow!(
                "durée de validité invalide pour « {concept} » : {d}. Une valeur qui périme \
                 immédiatement n'est pas une valeur, c'est un calcul à refaire à chaque fois."
            )
            .into());
        }
    }
    if nouvelle.relative_a.as_deref().map(str::trim) == Some(concept) {
        return Err(anyhow::anyhow!(
            "« {concept} » ne peut pas périmer par rapport à lui-même."
        )
        .into());
    }

    sqlx::query(
        "INSERT INTO validite (uid, concept, duree_secondes, relative_a) VALUES (?, ?, ?, ?) \
         ON CONFLICT(concept) DO UPDATE SET \
           duree_secondes = excluded.duree_secondes, relative_a = excluded.relative_a, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(concept)
    .bind(nouvelle.duree_secondes)
    .bind(nouvelle.relative_a.as_deref().map(str::trim))
    .execute(db)
    .await?;

    obtenir(db, concept)
        .await?
        .ok_or_else(|| anyhow::anyhow!("validité introuvable après déclaration").into())
}

/// La règle d'un concept, `None` s'il n'en a pas (le cas le plus courant : la
/// plupart des valeurs ne périment pas).
pub async fn obtenir(db: &Db, concept: &str) -> AppResult<Option<Validite>> {
    let ligne = sqlx::query_as::<_, Validite>(
        "SELECT id, uid, concept, duree_secondes, relative_a FROM validite WHERE concept = ?",
    )
    .bind(concept.trim())
    .fetch_optional(db)
    .await?;
    Ok(ligne)
}

/// Toutes les règles déclarées.
pub async fn lister(db: &Db) -> AppResult<Vec<Validite>> {
    let lignes = sqlx::query_as::<_, Validite>(
        "SELECT id, uid, concept, duree_secondes, relative_a FROM validite ORDER BY concept",
    )
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Retire la règle : la valeur cesse de périmer.
pub async fn retirer(db: &Db, concept: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM validite WHERE concept = ?")
        .bind(concept.trim())
        .execute(db)
        .await?;
    Ok(())
}

/// Une valeur périmée, et **pourquoi** elle l'est.
#[derive(Debug, Clone, Serialize, PartialEq, FromRow)]
pub struct Perime {
    pub concept: String,
    pub parce_que: String,
}

/// **Ce qui est périmé** pour ce projet, avec la raison.
///
/// Une seule requête : un plan qui interrogerait la validité concept par concept
/// paierait la fraîcheur plus cher que le calcul qu'elle évite.
pub async fn perimes(db: &Db, projet_id: i64) -> AppResult<Vec<Perime>> {
    let lignes = sqlx::query_as::<_, Perime>(
        "SELECT m.concept AS concept, \
                CASE \
                  WHEN v.duree_secondes IS NOT NULL \
                       AND (strftime('%s','now') - strftime('%s', m.maj_le)) > v.duree_secondes \
                  THEN 'la valeur a plus de ' || v.duree_secondes || ' seconde(s)' \
                  ELSE '« ' || v.relative_a || ' » a changé depuis' \
                END AS parce_que \
         FROM memoire m JOIN validite v ON v.concept = m.concept \
         WHERE m.projet_id = ? AND ( \
              ( v.duree_secondes IS NOT NULL \
                AND (strftime('%s','now') - strftime('%s', m.maj_le)) > v.duree_secondes ) \
           OR ( v.relative_a IS NOT NULL AND EXISTS ( \
                  SELECT 1 FROM memoire autre \
                  WHERE autre.projet_id = m.projet_id AND autre.concept = v.relative_a \
                    AND autre.maj_le > m.maj_le ) ) \
         ) ORDER BY m.concept",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Les concepts dont la valeur est connue **et encore valable**.
///
/// C'est ce que consulte la comparaison d'une recette : un ingrédient périmé y
/// est traité exactement comme absent — ni plus, ni moins.
pub async fn concepts_frais(db: &Db, projet_id: i64) -> AppResult<Vec<String>> {
    let connus = crate::memoire::concepts_connus(db, projet_id).await?;
    let perimes = perimes(db, projet_id).await?;
    Ok(connus
        .into_iter()
        .filter(|c| !perimes.iter().any(|p| &p.concept == c))
        .collect())
}
