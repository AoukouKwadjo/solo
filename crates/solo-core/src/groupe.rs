//! Le groupe de projets — tâche d'idéation `intra-groupe-projet`.
//!
//! « L'ensemble de projets qui se ressemblent assez pour **partager une
//! organisation**. C'est la portée du contexte global, et sans elle celui-ci
//! n'a pas de sujet. »
//!
//! ## L'une des deux racines
//!
//! Le graphe de dépendances de l'idéation `intrafassage` n'a que deux points
//! d'entrée : celui-ci, qui ouvre toute la branche des contextes, et
//! `intra-sujet-vocabulaire`, qui ouvre celle du routage. Rien ici ne dépend de
//! quoi que ce soit d'autre.
//!
//! ## Ce que le module refuse
//!
//! Deux refus, tous deux à l'écriture, tous deux dans le schéma plutôt que dans
//! ce fichier — parce qu'une règle portée par le code se contourne en appelant
//! ailleurs :
//!
//! 1. **Un groupe sans ressemblance déclarée.** `CHECK` non vide. Un groupe qui
//!    ne sait pas dire ce qui rassemble ses membres n'a aucun critère pour juger
//!    son organisation juste ou fausse ; c'est le même filtre que
//!    `intra-module-admission` appliqué un cran plus haut.
//! 2. **Un projet dans deux groupes.** Index UNIQUE sur `projet_id`. Deux
//!    groupes voudraient dire deux contextes globaux, donc deux organisations,
//!    donc aucune.
//!
//! ## Ce qu'il ne fait pas
//!
//! Il ne devine rien. Il n'existe **aucune fonction** qui proposerait un groupe
//! à partir d'un tag, d'un type de projet ou d'un chemin — et un test structurel
//! s'en assure. La tentation est réelle : les 43 projets du dépôt ont déjà des
//! tags, et en déduire des groupes prendrait dix lignes. Ces dix lignes feraient
//! bouger l'interface le jour où quelqu'un range son bureau.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Un groupe déclaré.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Groupe {
    pub id: i64,
    pub uid: String,
    pub code: String,
    pub nom: String,
    /// Ce qui fait que ces projets se ressemblent. Jamais vide.
    pub ressemblance: String,
    pub ordre: i64,
}

/// Ce qu'il faut fournir pour déclarer un groupe.
#[derive(Debug, Clone, Deserialize)]
pub struct NouveauGroupe {
    pub code: String,
    pub nom: String,
    pub ressemblance: String,
    #[serde(default)]
    pub ordre: i64,
}

/// Un groupe et ses membres, pour l'affichage.
#[derive(Debug, Clone, Serialize)]
pub struct GroupeAvecMembres {
    #[serde(flatten)]
    pub groupe: Groupe,
    pub projet_ids: Vec<i64>,
}

const CHAMPS: &str = "id, uid, code, nom, ressemblance, ordre";

/// Tous les groupes déclarés, dans l'ordre voulu.
pub async fn lister(db: &Db) -> AppResult<Vec<Groupe>> {
    let groupes = sqlx::query_as::<_, Groupe>(&format!(
        "SELECT {CHAMPS} FROM groupe_projet ORDER BY ordre, nom"
    ))
    .fetch_all(db)
    .await?;
    Ok(groupes)
}

/// Un groupe par son code.
pub async fn par_code(db: &Db, code: &str) -> AppResult<Option<Groupe>> {
    let groupe = sqlx::query_as::<_, Groupe>(&format!(
        "SELECT {CHAMPS} FROM groupe_projet WHERE code = ?"
    ))
    .bind(code.trim())
    .fetch_optional(db)
    .await?;
    Ok(groupe)
}

/// Déclare un groupe, ou corrige celui qui porte déjà ce code.
///
/// La ressemblance est obligatoire ici **et** dans le schéma. Le doublon est
/// volontaire : le message d'erreur du `CHECK` SQLite ne dit pas quoi faire,
/// celui-ci si.
pub async fn declarer(db: &Db, nouveau: &NouveauGroupe) -> AppResult<Groupe> {
    let code = nouveau.code.trim();
    let nom = nouveau.nom.trim();
    let ressemblance = nouveau.ressemblance.trim();

    if code.is_empty() || nom.is_empty() {
        return Err(anyhow::anyhow!("un groupe demande un code et un nom").into());
    }
    if ressemblance.is_empty() {
        return Err(anyhow::anyhow!(
            "le groupe « {nom} » doit dire ce qui rassemble ses projets : sans ce \
             critère, rien ne permettra de juger si son organisation est juste"
        )
        .into());
    }

    sqlx::query(
        "INSERT INTO groupe_projet (uid, code, nom, ressemblance, ordre) \
         VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT(code) DO UPDATE SET \
           nom = excluded.nom, ressemblance = excluded.ressemblance, \
           ordre = excluded.ordre, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(code)
    .bind(nom)
    .bind(ressemblance)
    .bind(nouveau.ordre)
    .execute(db)
    .await?;

    par_code(db, code)
        .await?
        .ok_or_else(|| anyhow::anyhow!("groupe « {code} » introuvable après écriture").into())
}

/// Range un projet dans un groupe. Il en sort de son précédent : un projet
/// n'appartient qu'à un seul groupe, et déplacer est le geste courant.
pub async fn rattacher(db: &Db, groupe_code: &str, projet_id: i64) -> AppResult<()> {
    let groupe = par_code(db, groupe_code).await?.ok_or_else(|| {
        anyhow::Error::msg(format!(
            "groupe « {groupe_code} » inconnu — déclarez-le avant d'y ranger un projet"
        ))
    })?;

    sqlx::query(
        "INSERT INTO groupe_projet_membre (groupe_id, projet_id) VALUES (?, ?) \
         ON CONFLICT(projet_id) DO UPDATE SET \
           groupe_id = excluded.groupe_id, \
           depuis_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(groupe.id)
    .bind(projet_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Sort un projet de son groupe. Il n'en a alors plus, et c'est un état
/// légitime : le socle de présentation le couvre (`intra-socle-presentation`).
pub async fn detacher(db: &Db, projet_id: i64) -> AppResult<()> {
    sqlx::query("DELETE FROM groupe_projet_membre WHERE projet_id = ?")
        .bind(projet_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Le groupe d'un projet, s'il en a un.
///
/// C'est **la** question que pose la couche de présentation à l'ouverture d'un
/// projet : elle détermine quel contexte global s'applique.
pub async fn du_projet(db: &Db, projet_id: i64) -> AppResult<Option<Groupe>> {
    let groupe = sqlx::query_as::<_, Groupe>(
        "SELECT g.id, g.uid, g.code, g.nom, g.ressemblance, g.ordre \
         FROM groupe_projet g \
         JOIN groupe_projet_membre m ON m.groupe_id = g.id \
         WHERE m.projet_id = ?",
    )
    .bind(projet_id)
    .fetch_optional(db)
    .await?;
    Ok(groupe)
}

/// Les projets d'un groupe.
pub async fn membres(db: &Db, groupe_code: &str) -> AppResult<Vec<i64>> {
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT m.projet_id FROM groupe_projet_membre m \
         JOIN groupe_projet g ON g.id = m.groupe_id \
         WHERE g.code = ? ORDER BY m.projet_id",
    )
    .bind(groupe_code.trim())
    .fetch_all(db)
    .await?;
    Ok(ids)
}

/// Les groupes avec leurs membres, en une passe — ce que consomme l'écran.
pub async fn lister_avec_membres(db: &Db) -> AppResult<Vec<GroupeAvecMembres>> {
    let groupes = lister(db).await?;
    let mut sortie = Vec::with_capacity(groupes.len());
    for groupe in groupes {
        let projet_ids = membres(db, &groupe.code).await?;
        sortie.push(GroupeAvecMembres { groupe, projet_ids });
    }
    Ok(sortie)
}
