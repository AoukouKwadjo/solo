//! Le point de résolution unique — tâche d'idéation `archi-id-alias`.
//!
//! « Résoudre à l'entrée, en un seul endroit connu, les désignations lisibles
//! vers les identifiants internes. Les fichiers écrits à la main restent
//! inchangés, les relations continuent de se référencer par code. »
//!
//! ## Le compromis que ce module tient
//!
//! Deux exigences s'opposaient. D'un côté, `archi-id-interne` veut une identité
//! opaque, que rien d'humain ne détermine. De l'autre, les fichiers `.solo/`
//! sont **écrits à la main** et se réfèrent les uns aux autres par des codes
//! lisibles (`archi-id-alias`, `perf-lente`, …) — demander à quelqu'un d'écrire
//! `GMhvbqif1F096y7DNpH6gQ` dans un bloc `relations` serait absurde.
//!
//! La correspondance est donc **explicite et unique**, au lieu d'être refaite
//! au vol par chaque fonction qui en a besoin.
//!
//! ## Ce que ça remplace
//!
//! `resoudre_relations` construisait sa propre `HashMap<cle, id>`. Personne
//! d'autre ne pouvait la consulter, un code dupliqué y était arbitré par
//! l'ordre d'itération, et un code inconnu disparaissait sans laisser de trace.
//! Les deux derniers points sont le sujet de `archi-id-validation` ; ils
//! deviennent traitables du seul fait qu'il n'y a plus qu'un endroit à corriger.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Une désignation lisible et ce qu'elle vise.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Alias {
    pub id: i64,
    pub uid: String,
    pub projet_id: i64,
    pub code: String,
    pub element_uid: String,
}

/// Ce qu'il est advenu d'une tentative de désignation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enregistrement {
    /// La désignation est posée (ou repointée vers le même élément).
    Posee,
    /// Rien n'a changé : le code désigne déjà **un autre** élément vivant.
    /// Une anomalie a été consignée.
    Conflit,
    /// Pas de désignation à poser — ce n'est pas une erreur.
    Aucune,
}

/// Déclare (ou corrige) la désignation d'un élément.
///
/// Appelé **à l'entrée**, une seule fois, depuis la persistance des éléments.
/// Ré-ingérer le même élément repointe sa désignation vers lui-même, ce qui ne
/// change rien : c'est l'élément qui est stable, pas le chemin par lequel on le
/// nomme.
///
/// En revanche, si le code désigne **déjà un autre élément**, on ne repointe
/// pas : le premier arrivé garde son nom, et l'ambiguïté est consignée
/// (`archi-id-validation`). Écraser silencieusement ferait disparaître un lien
/// que quelqu'un a écrit à la main, sans que rien ne le signale.
pub async fn enregistrer(
    db: &Db,
    projet_id: i64,
    code: &str,
    element_uid: &str,
) -> AppResult<Enregistrement> {
    let code = code.trim();
    if code.is_empty() {
        return Ok(Enregistrement::Aucune);
    }

    // Le code désigne-t-il déjà autre chose ? La question ne se pose que si la
    // cible existe encore : un élément supprimé emporte sa désignation (CASCADE),
    // donc un `element_uid` orphelin ne peut pas subsister ici.
    let existant: Option<String> =
        sqlx::query_scalar("SELECT element_uid FROM alias WHERE projet_id = ? AND code = ?")
            .bind(projet_id)
            .bind(code)
            .fetch_optional(db)
            .await?;

    if let Some(deja) = existant {
        if deja != element_uid {
            crate::anomalie::signaler(
                db,
                projet_id,
                crate::anomalie::CODE_DUPLIQUE,
                code,
                &format!(
                    "deux éléments revendiquent le code « {code} » ; \
                     il continue de désigner {deja}, le second est entré sans désignation. \
                     Renomme l'un des deux pour que les liens qui s'y réfèrent soient sans ambiguïté."
                ),
            )
            .await?;
            return Ok(Enregistrement::Conflit);
        }
        return Ok(Enregistrement::Posee); // déjà pointé sur le bon élément
    }

    sqlx::query("INSERT INTO alias (uid, projet_id, code, element_uid) VALUES (?, ?, ?, ?)")
        .bind(crate::identite::nouvel_uid())
        .bind(projet_id)
        .bind(code)
        .bind(element_uid)
        .execute(db)
        .await?;
    Ok(Enregistrement::Posee)
}

/// Résout une désignation. `None` = inconnue — jamais une identité inventée.
pub async fn resoudre(db: &Db, projet_id: i64, code: &str) -> AppResult<Option<String>> {
    let uid: Option<String> =
        sqlx::query_scalar("SELECT element_uid FROM alias WHERE projet_id = ? AND code = ?")
            .bind(projet_id)
            .bind(code.trim())
            .fetch_optional(db)
            .await?;
    Ok(uid)
}

/// Toute la correspondance d'un projet, en une requête.
///
/// C'est la forme qu'utilise la résolution des relations : des centaines de
/// liens à résoudre ne doivent pas produire des centaines d'allers-retours.
pub async fn table(db: &Db, projet_id: i64) -> AppResult<HashMap<String, String>> {
    let lignes: Vec<(String, String)> =
        sqlx::query_as("SELECT code, element_uid FROM alias WHERE projet_id = ?")
            .bind(projet_id)
            .fetch_all(db)
            .await?;
    Ok(lignes.into_iter().collect())
}

/// Les désignations connues d'un projet, pour l'inspection et l'interface.
pub async fn lister(db: &Db, projet_id: i64) -> AppResult<Vec<Alias>> {
    let lignes = sqlx::query_as::<_, Alias>(
        "SELECT id, uid, projet_id, code, element_uid FROM alias \
         WHERE projet_id = ? ORDER BY code",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}
