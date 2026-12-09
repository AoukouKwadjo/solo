//! Le vocabulaire des sujets présentables — tâche `intra-sujet-vocabulaire`.
//!
//! « Nommer, dans un vocabulaire contrôlé, **ce qu'il y a à montrer**. […] C'est
//! le préalable absolu : tant qu'il n'existe pas de terme pour « la chose à
//! montrer », le seul endroit capable de décider est celui qui connaît le type
//! concret, c'est-à-dire le composant. »
//!
//! ## Ce que ce module rend possible
//!
//! Aujourd'hui, `RenduElement.tsx` porte un branchement de **quarante cas** sur
//! `type_code`. Ce n'est pas un défaut de style : c'est le seul endroit du
//! système qui sait de quoi on parle, donc le seul qui peut décider. Nommer les
//! sujets déplace cette connaissance dans la base, et le branchement redevient
//! ce qu'il aurait dû être — une correspondance (`intra-composant-nomme`).
//!
//! ## Deux vocabulaires, deux politiques
//!
//! La distinction de S15, reprise telle quelle :
//!
//! - le **genre** vit au registre `genre-sujet`, **ouvert** — inventer un genre
//!   n'est pas un acte de code ;
//! - le **sujet** vit en table, **déclaré** — un code inconnu est refusé.
//!
//! Le second point est le plus important, et il vient d'une leçon payée : en S10,
//! **67 liens réels disparaissaient sans trace** parce qu'un code orphelin ne
//! provoquait rien. Une vue qui désignerait un sujet inexistant ferait pareil —
//! elle ne montrerait rien, silencieusement.
//!
//! ## Un sujet ne porte aucune donnée
//!
//! « L'état d'une recette » est un sujet ; la recette est ailleurs. C'est ce
//! découplage qui permet à deux vues très différentes de montrer la même chose
//! sans se connaître, et c'est la condition du nœud OU du graphe.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;
use crate::registre;

/// Registre (ouvert) des genres de sujets.
pub const REGISTRE_GENRE: &str = "genre-sujet";

/// Un sujet déclaré.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Sujet {
    pub id: i64,
    pub uid: String,
    pub genre: String,
    pub code: String,
    pub libelle: String,
    pub description: String,
}

/// Ce qu'il faut pour déclarer un sujet.
#[derive(Debug, Clone, Deserialize)]
pub struct NouveauSujet {
    pub genre: String,
    pub code: String,
    pub libelle: String,
    #[serde(default)]
    pub description: String,
}

const CHAMPS: &str = "id, uid, genre, code, libelle, description";

/// Déclare un sujet, ou corrige celui qui porte ce code.
///
/// Refuse un genre absent du registre. Le message nomme **tous** les genres
/// connus d'un coup : c'est la politique de S15, et elle vient d'un constat
/// simple — quand on se trompe de terme, la liste des termes valides est
/// exactement ce qu'on cherche.
pub async fn declarer(db: &Db, nouveau: &NouveauSujet) -> AppResult<Sujet> {
    let genre = nouveau.genre.trim();
    let code = nouveau.code.trim();
    let libelle = nouveau.libelle.trim();

    if genre.is_empty() || code.is_empty() || libelle.is_empty() {
        return Err(anyhow::anyhow!("un sujet demande un genre, un code et un libellé").into());
    }

    let genres = registre::codes(db, REGISTRE_GENRE).await?;
    if !genres.iter().any(|g| g == genre) {
        let connus = if genres.is_empty() {
            "aucun genre n'est encore déclaré".to_string()
        } else {
            format!("genres connus : {}", genres.join(", "))
        };
        return Err(anyhow::anyhow!(
            "genre de sujet inconnu : « {genre} ». {connus}. Un genre s'ajoute au \
             registre « {REGISTRE_GENRE} » — c'est de la donnée, pas du code"
        )
        .into());
    }

    sqlx::query(
        "INSERT INTO sujet_presentable (uid, genre, code, libelle, description) \
         VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT(code) DO UPDATE SET \
           genre = excluded.genre, libelle = excluded.libelle, \
           description = excluded.description, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(genre)
    .bind(code)
    .bind(libelle)
    .bind(nouveau.description.trim())
    .execute(db)
    .await?;

    par_code(db, code)
        .await?
        .ok_or_else(|| anyhow::anyhow!("sujet « {code} » introuvable après écriture").into())
}

/// Un sujet par son code.
pub async fn par_code(db: &Db, code: &str) -> AppResult<Option<Sujet>> {
    let sujet = sqlx::query_as::<_, Sujet>(&format!(
        "SELECT {CHAMPS} FROM sujet_presentable WHERE code = ?"
    ))
    .bind(code.trim())
    .fetch_optional(db)
    .await?;
    Ok(sujet)
}

/// Tout le vocabulaire, ou un genre seulement.
pub async fn lister(db: &Db, genre: Option<&str>) -> AppResult<Vec<Sujet>> {
    let sujets = match genre {
        Some(g) => {
            sqlx::query_as::<_, Sujet>(&format!(
                "SELECT {CHAMPS} FROM sujet_presentable WHERE genre = ? ORDER BY code"
            ))
            .bind(g.trim())
            .fetch_all(db)
            .await?
        }
        None => {
            sqlx::query_as::<_, Sujet>(&format!(
                "SELECT {CHAMPS} FROM sujet_presentable ORDER BY genre, code"
            ))
            .fetch_all(db)
            .await?
        }
    };
    Ok(sujets)
}

/// Exige qu'un sujet existe, et le rend.
///
/// C'est la fonction que la table de routage appelle : une vue déclarée pour un
/// sujet inconnu est refusée **à l'écriture**, jamais découverte à l'affichage
/// sous la forme d'un écran vide.
pub async fn exiger(db: &Db, code: &str) -> AppResult<Sujet> {
    match par_code(db, code).await? {
        Some(sujet) => Ok(sujet),
        None => {
            let proches = lister(db, None).await?;
            let liste = if proches.is_empty() {
                "aucun sujet n'est encore déclaré".to_string()
            } else {
                let codes: Vec<&str> = proches.iter().map(|s| s.code.as_str()).take(12).collect();
                format!("sujets déclarés : {}", codes.join(", "))
            };
            Err(anyhow::anyhow!(
                "sujet inconnu : « {code} ». {liste}. Déclarez-le avant de lui \
                 attacher une vue — sinon la vue ne montrerait rien, sans erreur"
            )
            .into())
        }
    }
}

/// Retire un sujet du vocabulaire.
///
/// Les vues qui le désignaient tombent avec lui (cascade côté schéma, posée par
/// la migration de la table de routage). Retirer un sujet dont des vues dépendent
/// est une décision, pas un accident : `impact::analyser` est là pour la préparer.
pub async fn retirer(db: &Db, code: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM sujet_presentable WHERE code = ?")
        .bind(code.trim())
        .execute(db)
        .await?;
    Ok(())
}
