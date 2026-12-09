//! Module invité chez un autre — tâche `intra-module-invite`.
//!
//! « Le découpage en modules est un découpage de **responsabilité**, pas de
//! cloisonnement. […] Sans cette action, un signal important n'a que le module
//! qui l'a produit pour être vu, c'est-à-dire souvent le module que l'on n'a
//! pas ouvert. »
//!
//! ## La même porte que l'orchestrateur
//!
//! Le mécanisme de S46 est repris tel quel : le journal réveille, on écarte ce
//! qui est dérivé, on évalue des conditions d'état, on **dépose** sans rien
//! exécuter. Ce module ne réécrit rien de tout ça — `orchestrateur::reagir`
//! l'appelle au même passage, sur le même curseur.
//!
//! Ce qui est nouveau est seulement ce qu'on dépose : une **invitation** plutôt
//! qu'une réaction. Une réaction demande de dérouler une recette ; une
//! invitation demande de montrer un sujet chez un autre module.
//!
//! ## Un invité ne s'installe pas
//!
//! Le squelette rend un invité en **appel à l'action** — pas en plein. Il dit
//! qu'il y a quelque chose à voir ailleurs, avec de quoi y aller. S'il se
//! rendait pleinement, chaque module finirait par contenir les autres, et la
//! distance bornée n'aurait plus de sens.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

pub const EN_ATTENTE: &str = "en-attente";
pub const VUE: &str = "vue";
pub const CLOSE: &str = "close";

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Regle {
    pub id: i64,
    pub uid: String,
    pub code: String,
    pub libelle: String,
    pub condition: String,
    pub sujet_condition: String,
    pub sujet_code: String,
    pub module_hote: String,
    pub page_hote: String,
    pub actif: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NouvelleRegle {
    pub code: String,
    #[serde(default)]
    pub libelle: String,
    pub condition: String,
    pub sujet_condition: String,
    pub sujet_code: String,
    pub module_hote: String,
    pub page_hote: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Invitation {
    pub id: i64,
    pub uid: String,
    pub projet_id: i64,
    pub regle: String,
    pub parce_que: String,
    pub rang: i64,
    pub sujet: String,
    pub statut: String,
}

const CHAMPS_REGLE: &str = "id, uid, code, libelle, condition, sujet_condition, sujet_code, \
     module_hote, page_hote, actif";
const CHAMPS_INV: &str = "id, uid, projet_id, regle, parce_que, rang, sujet, statut";

/// Déclare une règle d'invitation. Trois refus : condition inconnue, sujet
/// inconnu, module hôte absent du catalogue.
pub async fn declarer(db: &Db, n: &NouvelleRegle) -> AppResult<Regle> {
    let condition = crate::declencheur::condition(&n.condition).ok_or_else(|| {
        let codes: Vec<&str> = crate::declencheur::CONDITIONS.iter().map(|c| c.code).collect();
        anyhow::Error::msg(format!(
            "condition inconnue : « {} ». Conditions connues : {}",
            n.condition,
            codes.join(", ")
        ))
    })?;
    let sujet = crate::sujet::exiger(db, &n.sujet_code).await?;
    if crate::contexte_global::module(db, &n.module_hote).await?.is_none() {
        return Err(anyhow::anyhow!("module hôte « {} » absent du catalogue", n.module_hote).into());
    }

    sqlx::query(
        "INSERT INTO invitation_regle \
         (uid, code, libelle, condition, sujet_condition, sujet_code, module_hote, page_hote) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(code) DO UPDATE SET libelle = excluded.libelle, \
           condition = excluded.condition, sujet_condition = excluded.sujet_condition, \
           sujet_code = excluded.sujet_code, module_hote = excluded.module_hote, \
           page_hote = excluded.page_hote, actif = 1",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(n.code.trim())
    .bind(n.libelle.trim())
    .bind(condition.code)
    .bind(n.sujet_condition.trim())
    .bind(&sujet.code)
    .bind(n.module_hote.trim())
    .bind(n.page_hote.trim())
    .execute(db)
    .await?;

    Ok(sqlx::query_as::<_, Regle>(&format!(
        "SELECT {CHAMPS_REGLE} FROM invitation_regle WHERE code = ?"
    ))
    .bind(n.code.trim())
    .fetch_one(db)
    .await?)
}

pub async fn regles(db: &Db) -> AppResult<Vec<Regle>> {
    Ok(sqlx::query_as::<_, Regle>(&format!(
        "SELECT {CHAMPS_REGLE} FROM invitation_regle WHERE actif = 1 ORDER BY code"
    ))
    .fetch_all(db)
    .await?)
}

/// **Évalue les règles et dépose** les invitations dont la condition est vraie.
///
/// Appelée par `orchestrateur::reagir` avec le rang et le sujet qui ont
/// réveillé : c'est la seconde garde de S46, toute intervention garde sa trace.
/// Rend ce qui a été **nouvellement** déposé — le même rang peut être relu.
pub async fn deposer_satisfaites(
    db: &Db,
    projet_id: i64,
    rang: i64,
    sujet: &str,
) -> AppResult<Vec<Invitation>> {
    let mut deposees = Vec::new();
    for regle in regles(db).await? {
        let Some(parce_que) = crate::declencheur::satisfaite(
            db,
            projet_id,
            &regle.condition,
            &regle.sujet_condition,
        )
        .await?
        else {
            continue;
        };
        let res = sqlx::query(
            "INSERT INTO invitation (uid, projet_id, regle, parce_que, rang, sujet) \
             VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT(projet_id, regle, rang) DO NOTHING",
        )
        .bind(crate::identite::nouvel_uid())
        .bind(projet_id)
        .bind(&regle.code)
        .bind(&parce_que)
        .bind(rang)
        .bind(sujet)
        .execute(db)
        .await?;
        if res.rows_affected() > 0 {
            let inv = sqlx::query_as::<_, Invitation>(&format!(
                "SELECT {CHAMPS_INV} FROM invitation WHERE id = ?"
            ))
            .bind(res.last_insert_rowid())
            .fetch_one(db)
            .await?;
            deposees.push(inv);
        }
    }
    Ok(deposees)
}

/// Les invitations en attente pour une page hôte, avec leur règle. Une seule
/// par règle — la plus récente : un signal répété n'informe pas davantage.
pub async fn pour_page(
    db: &Db,
    projet_id: i64,
    module: &str,
    page: &str,
) -> AppResult<Vec<(Invitation, Regle)>> {
    let lignes: Vec<Invitation> = sqlx::query_as(
        "SELECT i.id, i.uid, i.projet_id, i.regle, i.parce_que, i.rang, i.sujet, i.statut \
         FROM invitation i JOIN invitation_regle r ON r.code = i.regle \
         WHERE i.projet_id = ? AND i.statut = 'en-attente' AND r.actif = 1 \
           AND r.module_hote = ? AND r.page_hote = ? \
         ORDER BY i.rang DESC",
    )
    .bind(projet_id)
    .bind(module.trim())
    .bind(page.trim())
    .fetch_all(db)
    .await?;
    let toutes = regles(db).await?;
    let mut sortie: Vec<(Invitation, Regle)> = Vec::new();
    for inv in lignes {
        if let Some(r) = toutes.iter().find(|r| r.code == inv.regle) {
            if sortie.iter().any(|(_, x)| x.code == r.code) {
                continue;
            }
            sortie.push((inv, r.clone()));
        }
    }
    Ok(sortie)
}

pub async fn en_attente(db: &Db, projet_id: i64) -> AppResult<Vec<Invitation>> {
    Ok(sqlx::query_as::<_, Invitation>(&format!(
        "SELECT {CHAMPS_INV} FROM invitation WHERE projet_id = ? AND statut = 'en-attente' \
         ORDER BY rang DESC"
    ))
    .bind(projet_id)
    .fetch_all(db)
    .await?)
}

/// Clôt une invitation. `vue` = ouverte par la personne ; `close` = plus lieu
/// d'être. Jamais supprimée : la trace reste.
pub async fn clore(db: &Db, id: i64, statut: &str) -> AppResult<()> {
    if statut != VUE && statut != CLOSE {
        return Err(anyhow::anyhow!("statut de clôture inconnu : « {statut} »").into());
    }
    sqlx::query(
        "UPDATE invitation SET statut = ?, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE id = ?",
    )
    .bind(statut)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}
