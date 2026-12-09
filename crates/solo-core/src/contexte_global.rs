//! Le contexte global — tâches `intra-contexte-global` et
//! `intra-module-admission`.
//!
//! « Déclarer, pour un groupe de projets, **comment organiser les données** :
//! quels modules graphiques existent, dans quel ordre, et ce que chacun prend
//! en charge. »
//!
//! ## La couche inférieure de tout le reste
//!
//! Trois choses en dépendent : le contexte local, qui la surcharge sans la
//! remplacer ; le socle de présentation, qui l'amorce ; et la proposition
//! d'organisation, qui est **le seul geste autorisé à la modifier** une fois
//! posée.
//!
//! ## Sa qualité principale est de ne pas bouger
//!
//! > « Une organisation qui change souvent n'organise rien. »
//!
//! Ce n'est pas une remarque d'ergonomie, c'est ce qui rend la performance
//! gratuite. Parce qu'elle est stable, elle se résout **une fois** et se garde
//! (`intra-resolution-gardee`). Les deux priorités du cadrage — les contextes
//! d'abord, la performance ensuite — se rejoignent donc dans cette seule
//! déclaration, et la seconde ne reçoit aucun chantier à elle.
//!
//! ## Le critère d'admission
//!
//! Un module doit répondre à **une** question : quel problème est plus facile à
//! régler ici qu'ailleurs ? La réponse est une colonne non vide, pas une revue.
//! Ce qui n'est pas dans le schéma se contourne, et un catalogue se remplit
//! toujours par de bonnes raisons locales — cent-trente-neuf commandes servies
//! feraient cent-trente-neuf écrans.
//!
//! La règle vaut **aussi comme critère de suppression** : [`retirer`] existe, et
//! elle est faite pour être utilisée le jour où la réponse d'un module a cessé
//! d'être vraie.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;
use crate::groupe;

/// Un module graphique du catalogue.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Module {
    pub id: i64,
    pub uid: String,
    pub code: String,
    pub titre: String,
    /// Nom d'icône, **opaque au cœur** : seul le client sait le relire.
    pub icone: String,
    /// Quel problème est plus facile à régler ici qu'ailleurs. Jamais vide.
    pub probleme: String,
}

/// Ce qu'il faut pour admettre un module au catalogue.
#[derive(Debug, Clone, Deserialize)]
pub struct NouveauModule {
    pub code: String,
    pub titre: String,
    #[serde(default)]
    pub icone: String,
    pub probleme: String,
}

/// Un module tel qu'il figure dans l'organisation d'un groupe.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ModuleOrganise {
    pub code: String,
    pub titre: String,
    pub icone: String,
    pub probleme: String,
    pub ordre: i64,
    pub decide_le: String,
    pub motif: String,
}

const CHAMPS: &str = "id, uid, code, titre, icone, probleme";

/* ── Le catalogue ────────────────────────────────────────────────────────── */

/// Admet un module au catalogue, ou corrige celui qui porte ce code.
///
/// Le refus du problème vide est doublé : ici pour le message, dans le schéma
/// pour la garantie.
pub async fn admettre(db: &Db, nouveau: &NouveauModule) -> AppResult<Module> {
    let code = nouveau.code.trim();
    let titre = nouveau.titre.trim();
    let probleme = nouveau.probleme.trim();

    if code.is_empty() || titre.is_empty() {
        return Err(anyhow::anyhow!("un module demande un code et un titre").into());
    }
    if probleme.is_empty() {
        return Err(anyhow::anyhow!(
            "le module « {titre} » doit dire quel problème est plus facile à régler \
             ici qu'ailleurs — un module qui ne sait pas y répondre n'existe pas"
        )
        .into());
    }

    sqlx::query(
        "INSERT INTO module_graphique (uid, code, titre, icone, probleme) \
         VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT(code) DO UPDATE SET \
           titre = excluded.titre, icone = excluded.icone, \
           probleme = excluded.probleme, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(code)
    .bind(titre)
    .bind(nouveau.icone.trim())
    .bind(probleme)
    .execute(db)
    .await?;

    module(db, code)
        .await?
        .ok_or_else(|| anyhow::anyhow!("module « {code} » introuvable après écriture").into())
}

/// Un module du catalogue.
pub async fn module(db: &Db, code: &str) -> AppResult<Option<Module>> {
    let m = sqlx::query_as::<_, Module>(&format!(
        "SELECT {CHAMPS} FROM module_graphique WHERE code = ?"
    ))
    .bind(code.trim())
    .fetch_optional(db)
    .await?;
    Ok(m)
}

/// Tout le catalogue.
pub async fn catalogue(db: &Db) -> AppResult<Vec<Module>> {
    let modules = sqlx::query_as::<_, Module>(&format!(
        "SELECT {CHAMPS} FROM module_graphique ORDER BY code"
    ))
    .fetch_all(db)
    .await?;
    Ok(modules)
}

/// Retire un module du catalogue, et de toutes les organisations qui le
/// portaient (cascade).
///
/// C'est le versant que la tâche demande explicitement : « un module dont la
/// réponse a cessé d'être vraie doit pouvoir disparaître ». Un catalogue qui
/// ne sait qu'ajouter grossit toujours.
pub async fn retirer(db: &Db, code: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM module_graphique WHERE code = ?")
        .bind(code.trim())
        .execute(db)
        .await?;
    Ok(())
}

/* ── L'organisation d'un groupe ──────────────────────────────────────────── */

/// Place un module dans l'organisation d'un groupe.
///
/// `motif` dit **pourquoi** — il est vide quand la déclaration vient du socle,
/// et rempli quand elle vient d'une proposition acceptée. C'est ce qui rend le
/// changement réversible.
pub async fn organiser(
    db: &Db,
    groupe_code: &str,
    module_code: &str,
    ordre: i64,
    motif: &str,
) -> AppResult<()> {
    let groupe = groupe::par_code(db, groupe_code).await?.ok_or_else(|| {
        anyhow::Error::msg(format!(
            "groupe « {groupe_code} » inconnu — déclarez-le avant de l'organiser"
        ))
    })?;

    if module(db, module_code).await?.is_none() {
        return Err(anyhow::anyhow!(
            "module « {module_code} » absent du catalogue — un module s'admet avant \
             d'être organisé, et il s'admet en disant quel problème il règle"
        )
        .into());
    }

    sqlx::query(
        "INSERT INTO contexte_global (groupe_id, module_code, ordre, motif) \
         VALUES (?, ?, ?, ?) \
         ON CONFLICT(groupe_id, module_code) DO UPDATE SET \
           ordre = excluded.ordre, motif = excluded.motif, \
           decide_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(groupe.id)
    .bind(module_code.trim())
    .bind(ordre)
    .bind(motif.trim())
    .execute(db)
    .await?;
    Ok(())
}

/// Sort un module de l'organisation d'un groupe, sans le retirer du catalogue.
pub async fn desorganiser(db: &Db, groupe_code: &str, module_code: &str) -> AppResult<()> {
    sqlx::query(
        "DELETE FROM contexte_global WHERE module_code = ? AND groupe_id IN \
         (SELECT id FROM groupe_projet WHERE code = ?)",
    )
    .bind(module_code.trim())
    .bind(groupe_code.trim())
    .execute(db)
    .await?;
    Ok(())
}

/// L'organisation d'un groupe : ses modules, dans l'ordre de la navigation.
pub async fn organisation(db: &Db, groupe_code: &str) -> AppResult<Vec<ModuleOrganise>> {
    let modules = sqlx::query_as::<_, ModuleOrganise>(
        "SELECT m.code, m.titre, m.icone, m.probleme, c.ordre, c.decide_le, c.motif \
         FROM contexte_global c \
         JOIN module_graphique m ON m.code = c.module_code \
         JOIN groupe_projet g ON g.id = c.groupe_id \
         WHERE g.code = ? ORDER BY c.ordre, m.code",
    )
    .bind(groupe_code.trim())
    .fetch_all(db)
    .await?;
    Ok(modules)
}

/// L'organisation qui s'applique à un projet, par son groupe.
///
/// C'est **la** question posée à l'ouverture d'un projet.
///
/// Un projet sans groupe se rabat sur celui du socle
/// (`socle_presentation::GROUPE`) : c'est ce qui donne un écran utilisable à un
/// projet dont personne n'a rien déclaré. Ce n'est pas un cas particulier caché,
/// c'est la cascade connue avec un étage de plus — un projet rattaché à un vrai
/// groupe ne voit jamais celui-ci.
pub async fn du_projet(db: &Db, projet_id: i64) -> AppResult<Vec<ModuleOrganise>> {
    match groupe::du_projet(db, projet_id).await? {
        Some(g) => organisation(db, &g.code).await,
        None => organisation(db, crate::socle_presentation::GROUPE).await,
    }
}
