//! Audit **temps réel** d'une base de projet : on se connecte à la base cible et
//! on lit `information_schema` (structure réelle). En plus, on **historise** :
//! chaque audit dont la structure diffère du précédent est persisté en snapshot
//! (`bd_audit_snapshot`), ce qui permet d'afficher un journal des modifications.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::mysql::MySqlPool;

use crate::db::Db;
use crate::error::AppResult;

/// Paramètres de connexion à la base cible (issus de la connaissance du projet).
// SECURITY: identifiants fournis par l'appelant (aujourd'hui en clair depuis
// `.solo/db/`, à migrer vers le vault). Connexion d'audit, lecture seule.
#[derive(Debug, Deserialize)]
pub struct ConnexionBd {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub user: Option<String>,
    pub password: Option<String>,
    pub base: String,
}

#[derive(Debug, Serialize)]
pub struct TableAudit {
    pub nom: String,
    pub lignes: i64,
}

#[derive(Debug, Serialize, Clone)]
pub struct ColonneAudit {
    pub table: String,
    pub colonne: String,
    pub type_sql: String,
    pub nullable: bool,
    pub cle: String,
    /// Date du dernier changement de cette colonne (apparition ou type modifié),
    /// dérivée de l'historique des snapshots. `None` si non déterminable.
    pub modifie_le: Option<String>,
}

/// Une modification détectée entre deux snapshots successifs.
#[derive(Debug, Serialize)]
pub struct EvenementAudit {
    pub capture_le: String,
    pub ajouts: Vec<String>,
    pub suppressions: Vec<String>,
    pub modifications: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct AuditBd {
    pub tables: Vec<TableAudit>,
    pub colonnes: Vec<ColonneAudit>,
    /// Journal des modifications de structure (plus récent d'abord).
    pub historique: Vec<EvenementAudit>,
}

/// `table.colonne -> type` depuis un payload JSON `[{t,c,ty}]`.
fn carte(payload: &str) -> BTreeMap<String, String> {
    serde_json::from_str::<Vec<serde_json::Value>>(payload)
        .unwrap_or_default()
        .iter()
        .filter_map(|v| {
            Some((
                format!("{}.{}", v.get("t")?.as_str()?, v.get("c")?.as_str()?),
                v.get("ty")?.as_str()?.to_string(),
            ))
        })
        .collect()
}

/// Journal des modifications entre snapshots consécutifs (plus récent d'abord).
fn evenements(snaps: &[(String, String)]) -> Vec<EvenementAudit> {
    let mut out = Vec::new();
    for paire in snaps.windows(2) {
        let avant = carte(&paire[0].1);
        let apres = carte(&paire[1].1);
        let mut ajouts = Vec::new();
        let mut modifications = Vec::new();
        for (k, ty) in &apres {
            match avant.get(k) {
                None => ajouts.push(k.clone()),
                Some(o) if o != ty => modifications.push(format!("{k} : {o} → {ty}")),
                _ => {}
            }
        }
        let suppressions: Vec<String> =
            avant.keys().filter(|k| !apres.contains_key(*k)).cloned().collect();
        if !ajouts.is_empty() || !suppressions.is_empty() || !modifications.is_empty() {
            out.push(EvenementAudit {
                capture_le: paire[1].0.clone(),
                ajouts,
                suppressions,
                modifications,
            });
        }
    }
    out.reverse();
    out.truncate(20);
    out
}

/// Audit de la base cible + historisation dans la base de Solo (`db`).
pub async fn auditer(db: &Db, projet_id: i64, c: &ConnexionBd) -> AppResult<AuditBd> {
    if c.base.trim().is_empty() {
        return Err(anyhow::anyhow!("base de données non renseignée").into());
    }
    let host = c.host.as_deref().unwrap_or("127.0.0.1");
    let port = c.port.unwrap_or(3306);
    let user = c.user.as_deref().unwrap_or("root");
    let pwd = c.password.as_deref().unwrap_or("");
    let auth = if pwd.is_empty() {
        user.to_string()
    } else {
        format!("{user}:{pwd}")
    };
    let url = format!("mysql://{auth}@{host}:{port}/{base}", base = c.base);

    let cible = MySqlPool::connect(&url).await?;

    // CAST AS CHAR/SIGNED : MariaDB renvoie les colonnes d'information_schema en
    // binaire (BLOB) → sans cast, sqlx échoue à les décoder en String.
    let tables: Vec<(String, Option<i64>)> = sqlx::query_as(
        "SELECT CAST(TABLE_NAME AS CHAR), CAST(TABLE_ROWS AS SIGNED) \
         FROM information_schema.TABLES \
         WHERE TABLE_SCHEMA = ? AND TABLE_TYPE = 'BASE TABLE' ORDER BY TABLE_NAME",
    )
    .bind(&c.base)
    .fetch_all(&cible)
    .await?;

    let colonnes_brut: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT CAST(TABLE_NAME AS CHAR), CAST(COLUMN_NAME AS CHAR), \
                CAST(COLUMN_TYPE AS CHAR), CAST(IS_NULLABLE AS CHAR), CAST(COLUMN_KEY AS CHAR) \
         FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = ? \
         ORDER BY TABLE_NAME, ORDINAL_POSITION",
    )
    .bind(&c.base)
    .fetch_all(&cible)
    .await?;

    cible.close().await;

    let mut colonnes: Vec<ColonneAudit> = colonnes_brut
        .into_iter()
        .map(|(table, colonne, type_sql, nullable, cle)| ColonneAudit {
            table,
            colonne,
            type_sql,
            nullable: nullable.eq_ignore_ascii_case("YES"),
            cle,
            modifie_le: None,
        })
        .collect();

    // Historisation : payload verbeux verbatim (LONGTEXT, pas JSON, pour comparer
    // à l'identique) ; on n'insère un snapshot que si la structure a changé.
    let payload = serde_json::Value::Array(
        colonnes
            .iter()
            .map(|c| json!({ "t": c.table, "c": c.colonne, "ty": c.type_sql }))
            .collect(),
    )
    .to_string();

    let dernier: Option<String> = sqlx::query_scalar(
        "SELECT payload FROM bd_audit_snapshot WHERE projet_id = ? AND base = ? \
         ORDER BY id DESC LIMIT 1",
    )
    .bind(projet_id)
    .bind(&c.base)
    .fetch_optional(db)
    .await?;

    if dernier.as_deref() != Some(payload.as_str()) {
        sqlx::query(
            "INSERT INTO bd_audit_snapshot (projet_id, base, payload, capture_le) \
             VALUES (?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        )
        .bind(projet_id)
        .bind(&c.base)
        .bind(&payload)
        .execute(db)
        .await?;
    }

    let snaps: Vec<(String, String)> = sqlx::query_as(
        "SELECT capture_le, payload FROM bd_audit_snapshot \
         WHERE projet_id = ? AND base = ? ORDER BY id ASC",
    )
    .bind(projet_id)
    .bind(&c.base)
    .fetch_all(db)
    .await?;

    // Date de dernier changement par colonne : apparition ou changement de type.
    let mut prev: BTreeMap<String, String> = BTreeMap::new();
    let mut modifie: BTreeMap<String, String> = BTreeMap::new();
    for (date, payload) in &snaps {
        let cur = carte(payload);
        for (k, ty) in &cur {
            match prev.get(k) {
                None => {
                    modifie.insert(k.clone(), date.clone());
                }
                Some(o) if o != ty => {
                    modifie.insert(k.clone(), date.clone());
                }
                _ => {}
            }
        }
        prev = cur;
    }
    for col in &mut colonnes {
        col.modifie_le = modifie.get(&format!("{}.{}", col.table, col.colonne)).cloned();
    }

    Ok(AuditBd {
        tables: tables
            .into_iter()
            .map(|(nom, lignes)| TableAudit {
                nom,
                lignes: lignes.unwrap_or(0),
            })
            .collect(),
        colonnes,
        historique: evenements(&snaps),
    })
}
