//! Compter ce qui sert, et classer les vues par l'usage — tâches
//! `intra-observation-usage` et `intra-vue-mesure`.
//!
//! « Compter, pour chaque module, page et composant : **ouvert**, **retenu**,
//! **abandonné**. […] Trois compteurs par déclaration, incrémentés — jamais une
//! ligne par affichage. »
//!
//! ## Ce que « aboutir » veut dire pour une vue
//!
//! C'est le point que la tâche demandait de trancher, et la réponse retenue :
//!
//! > « une vue aboutit quand elle est **retenue** — regardée sans être repliée
//! > ni contournée. Ce qui rend une vue bonne n'est pas qu'elle s'affiche, c'est
//! > qu'on la garde. »
//!
//! ## Le miroir de S38, dimension inversée
//!
//! La mesure d'exécution corrige le coût **machine** d'une voie et ne touche
//! jamais à son coût d'attention — l'attention est une déclaration humaine
//! qu'une horloge ne sait pas mesurer. Ici c'est l'inverse : l'usage corrige le
//! coût **d'attention** d'une vue et ne touche jamais à son coût de rendu. Une
//! vue qu'on abandonne presque toujours coûte plus d'attention que déclaré —
//! elle est lue pour rien. Un test structurel tient cette frontière.
//!
//! ## La déclaration n'est jamais réécrite
//!
//! Comme en S38 : la correction s'applique **en mémoire**, sur la liste qu'on
//! est en train de classer. La ligne en base garde ce qui a été déclaré, et
//! c'est elle que l'écran montre — la supposition d'origine reste lisible, donc
//! discutable.
//!
//! ## Le seuil est celui de S38
//!
//! `OBSERVATIONS_MIN` est réexporté de `mesure`, pas redéclaré. « Un coup de
//! chance renverse un classement » est le même risque des deux côtés, et deux
//! seuils divergeraient.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;
use crate::vue::Vue;

/// Le seuil d'observations en dessous duquel rien n'est concluant — **celui de
/// la mesure d'exécution**, en un seul exemplaire.
pub use crate::mesure::OBSERVATIONS_MIN;

pub const MODULE: &str = "module";
pub const PAGE: &str = "page";
pub const COMPOSANT: &str = "composant";
pub const VUE: &str = "vue";
pub const NIVEAUX: &[&str] = &[MODULE, PAGE, COMPOSANT, VUE];

/// Ce qu'un geste a produit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Issue {
    /// Affiché ou ouvert.
    Ouvert,
    /// Regardé sans être replié ni contourné.
    Retenu,
    /// Replié, quitté aussitôt, ou jamais regardé.
    Abandonne,
}

impl Issue {
    pub fn depuis_code(code: &str) -> Option<Self> {
        match code.trim() {
            "ouvert" => Some(Issue::Ouvert),
            "retenu" => Some(Issue::Retenu),
            "abandonne" => Some(Issue::Abandonne),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Usage {
    pub id: i64,
    pub uid: String,
    pub niveau: String,
    pub cible: String,
    pub projet_id: Option<i64>,
    pub ouvert: i64,
    pub retenu: i64,
    pub abandonne: i64,
    pub premier_le: String,
    pub dernier_le: String,
}

impl Usage {
    /// Assez d'observations pour conclure ?
    pub fn concluant(&self) -> bool {
        self.ouvert >= OBSERVATIONS_MIN
    }

    /// La part des ouvertures qui ont été retenues. `None` avant toute ouverture.
    pub fn retention(&self) -> Option<f64> {
        if self.ouvert == 0 {
            None
        } else {
            Some(self.retenu as f64 / self.ouvert as f64)
        }
    }
}

const CHAMPS: &str =
    "id, uid, niveau, cible, projet_id, ouvert, retenu, abandonne, premier_le, dernier_le";

/// **Incrémente**, sans jamais écrire une ligne par affichage.
///
/// Incrémente à deux portées : celle du projet, et la globale (`projet_id NULL`).
/// La globale est la somme — mais on ne la recalcule pas à chaque lecture, on la
/// tient à jour.
pub async fn noter(
    db: &Db,
    niveau: &str,
    cible: &str,
    projet_id: Option<i64>,
    issue: Issue,
) -> AppResult<()> {
    if !NIVEAUX.contains(&niveau) {
        return Err(anyhow::anyhow!(
            "niveau d'usage inconnu : « {niveau} ». Niveaux : {}",
            NIVEAUX.join(", ")
        )
        .into());
    }
    let cible = cible.trim();
    if cible.is_empty() {
        return Err(anyhow::anyhow!("un usage demande une cible").into());
    }

    let (o, r, a) = match issue {
        Issue::Ouvert => (1, 0, 0),
        Issue::Retenu => (0, 1, 0),
        Issue::Abandonne => (0, 0, 1),
    };

    for portee in [projet_id, None] {
        sqlx::query(
            "INSERT INTO usage (uid, niveau, cible, projet_id, ouvert, retenu, abandonne) \
             VALUES (?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(niveau, cible, COALESCE(projet_id, 0)) DO UPDATE SET \
               ouvert = ouvert + excluded.ouvert, \
               retenu = retenu + excluded.retenu, \
               abandonne = abandonne + excluded.abandonne, \
               dernier_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
        )
        .bind(crate::identite::nouvel_uid())
        .bind(niveau)
        .bind(cible)
        .bind(portee)
        .bind(o)
        .bind(r)
        .bind(a)
        .execute(db)
        .await?;
        // Sans projet, une seule écriture — pas deux fois la même.
        if projet_id.is_none() {
            break;
        }
    }
    Ok(())
}

pub async fn lire(
    db: &Db,
    niveau: &str,
    cible: &str,
    projet_id: Option<i64>,
) -> AppResult<Option<Usage>> {
    Ok(sqlx::query_as::<_, Usage>(&format!(
        "SELECT {CHAMPS} FROM usage WHERE niveau = ? AND cible = ? \
         AND COALESCE(projet_id, 0) = COALESCE(?, 0)"
    ))
    .bind(niveau)
    .bind(cible.trim())
    .bind(projet_id)
    .fetch_optional(db)
    .await?)
}

/// Tous les compteurs d'un niveau, à une portée. Pour la carte et les motifs.
pub async fn lister(db: &Db, niveau: &str, projet_id: Option<i64>) -> AppResult<Vec<Usage>> {
    Ok(sqlx::query_as::<_, Usage>(&format!(
        "SELECT {CHAMPS} FROM usage WHERE niveau = ? \
         AND COALESCE(projet_id, 0) = COALESCE(?, 0) ORDER BY ouvert DESC, cible"
    ))
    .bind(niveau)
    .bind(projet_id)
    .fetch_all(db)
    .await?)
}

/* ── intra-vue-mesure ────────────────────────────────────────────────────── */

/// Le coût d'attention **constaté**, sur l'échelle 0..3, à partir de ce qui a
/// été retenu.
///
/// Une vue abandonnée plus d'une fois sur deux coûte **un cran de plus** : elle
/// est lue pour rien. Une vue retenue plus de neuf fois sur dix en coûte un de
/// moins : elle vaut ce qu'elle demande. Entre les deux, la déclaration tient.
///
/// Fonction pure : ce qui reclasse doit pouvoir être lu sans base, et testé sur
/// une table de valeurs. Les deux bornes (½ et 9/10) sont déclarées, jamais
/// dérivées de l'échantillon qu'elles jugent (S34, S39).
pub fn attention_constatee(declare: i64, retenu: i64, ouvert: i64) -> i64 {
    if ouvert == 0 {
        return declare;
    }
    let retention = retenu as f64 / ouvert as f64;
    if retention < 0.5 {
        (declare + 1).min(3)
    } else if retention > 0.9 {
        (declare - 1).max(0)
    } else {
        declare
    }
}

/// Ce qu'une correction a changé, et pourquoi. Aucun champ pour le coût de
/// rendu : l'usage ne le mesure pas, et la structure l'empêche d'y toucher.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Correction {
    pub vue_uid: String,
    pub cible: String,
    pub attention_declaree: i64,
    pub attention_constatee: i64,
    pub ouvert: i64,
    pub retenu: i64,
    pub parce_que: String,
}

/// Applique l'usage constaté à une liste de vues, **en mémoire**, avant le
/// classement. La déclaration en base ne bouge pas.
pub async fn corriger(db: &Db, projet_id: i64, vues: &mut [Vue]) -> AppResult<Vec<Correction>> {
    let mut corrections = Vec::new();
    for v in vues.iter_mut() {
        // La portée du projet d'abord, la globale sinon : un projet où une vue
        // a été jugée dix fois en sait plus sur elle que la moyenne des autres.
        let usage = match lire(db, VUE, &v.uid, Some(projet_id)).await? {
            Some(u) if u.concluant() => Some(u),
            _ => lire(db, VUE, &v.uid, None).await?.filter(Usage::concluant),
        };
        let Some(u) = usage else { continue };

        let constatee = attention_constatee(v.cout_attention, u.retenu, u.ouvert);
        if constatee == v.cout_attention {
            continue;
        }
        corrections.push(Correction {
            vue_uid: v.uid.clone(),
            cible: v.cible.clone(),
            attention_declaree: v.cout_attention,
            attention_constatee: constatee,
            ouvert: u.ouvert,
            retenu: u.retenu,
            parce_que: format!(
                "ouverte {} fois, retenue {} fois ({:.0} %) — coût d'attention {} au lieu \
                 de {} déclaré",
                u.ouvert,
                u.retenu,
                u.retention().unwrap_or(0.0) * 100.0,
                constatee,
                v.cout_attention
            ),
        });
        v.cout_attention = constatee;
    }
    Ok(corrections)
}
