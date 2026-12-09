//! Le registre déclaratif — tâche d'idéation `archi-registre-modules`.
//!
//! « Sortir des listes figées dans le code ce qui devrait être de la donnée.
//! […] **Les ajouter ne recompile rien.** »
//!
//! Une liste figée dans le binaire a trois défauts qu'on a tous rencontrés ici :
//! l'allonger demande une recompilation, personne d'autre que le développeur ne
//! peut la lire, et elle finit par mentir (cf. le `CHECK` fermé de
//! `ingestion.source`, qui écrivait `claude_mcp` pour un fichier).
//!
//! Un seul magasin pour plusieurs vocabulaires, distingués par le champ
//! `registre` :
//!
//! | registre | ce qu'il contient |
//! |---|---|
//! | `collection` | dossiers dont le nom de fichier est une donnée variable |
//! | `module` | dossiers de premier niveau de `.solo/` |
//! | `axe-exploration` | étapes de l'idéation |
//!
//! Inventer un registre ne demande **rien** : ni migration, ni code. C'est le
//! but ; c'est aussi pourquoi la colonne n'a pas de `CHECK`.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Noms des registres utilisés par le cœur. Ce sont des **repères de lecture**,
/// pas une énumération fermée : rien n'empêche d'en créer d'autres.
pub const COLLECTION: &str = "collection";
pub const MODULE: &str = "module";
pub const AXE_EXPLORATION: &str = "axe-exploration";

/// Une ligne de registre.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct EntreeRegistre {
    pub id: i64,
    pub uid: String,
    pub registre: String,
    pub code: String,
    pub libelle: Option<String>,
    pub description: Option<String>,
    pub ordre: i64,
    pub actif: i64,
}

/// Ce qu'il faut pour poser ou corriger une ligne.
#[derive(Debug, Clone, Deserialize)]
pub struct NouvelleEntree {
    pub registre: String,
    pub code: String,
    pub libelle: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub ordre: i64,
}

/// Toutes les lignes actives d'un registre, dans l'ordre déclaré.
pub async fn lister(db: &Db, registre: &str) -> AppResult<Vec<EntreeRegistre>> {
    let lignes = sqlx::query_as::<_, EntreeRegistre>(
        "SELECT id, uid, registre, code, libelle, description, ordre, actif \
         FROM registre_entree WHERE registre = ? AND actif = 1 \
         ORDER BY ordre, code",
    )
    .bind(registre)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Les seuls codes, pour les usages qui n'ont pas besoin du reste — c'est ce
/// que consommait l'ancienne constante `COLLECTIONS`.
pub async fn codes(db: &Db, registre: &str) -> AppResult<Vec<String>> {
    let codes: Vec<String> = sqlx::query_scalar(
        "SELECT code FROM registre_entree WHERE registre = ? AND actif = 1 \
         ORDER BY ordre, code",
    )
    .bind(registre)
    .fetch_all(db)
    .await?;
    Ok(codes)
}

/// Ajoute une ligne, ou met à jour celle qui porte déjà ce `(registre, code)`.
/// Réactive une ligne désactivée : redéclarer, c'est vouloir de nouveau.
pub async fn definir(db: &Db, nouvelle: &NouvelleEntree) -> AppResult<EntreeRegistre> {
    let code = nouvelle.code.trim();
    let registre = nouvelle.registre.trim();
    if code.is_empty() || registre.is_empty() {
        return Err(anyhow::anyhow!("registre et code sont obligatoires").into());
    }

    sqlx::query(
        "INSERT INTO registre_entree (uid, registre, code, libelle, description, ordre) \
         VALUES (?, ?, ?, ?, ?, ?) \
         ON CONFLICT(registre, code) DO UPDATE SET \
           libelle = excluded.libelle, description = excluded.description, \
           ordre = excluded.ordre, actif = 1, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(registre)
    .bind(code)
    .bind(&nouvelle.libelle)
    .bind(&nouvelle.description)
    .bind(nouvelle.ordre)
    .execute(db)
    .await?;

    let ligne = sqlx::query_as::<_, EntreeRegistre>(
        "SELECT id, uid, registre, code, libelle, description, ordre, actif \
         FROM registre_entree WHERE registre = ? AND code = ?",
    )
    .bind(registre)
    .bind(code)
    .fetch_one(db)
    .await?;
    Ok(ligne)
}

/// Désactive une ligne. On ne supprime pas : des éléments déjà ingérés peuvent
/// s'y référer, et une ligne disparue les laisserait sans explication.
pub async fn desactiver(db: &Db, registre: &str, code: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE registre_entree SET actif = 0, \
         maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE registre = ? AND code = ?",
    )
    .bind(registre)
    .bind(code)
    .execute(db)
    .await?;
    Ok(())
}
