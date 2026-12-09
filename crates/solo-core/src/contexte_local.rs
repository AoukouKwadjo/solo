//! Le contexte local — tâche `intra-contexte-local`.
//!
//! « Déclarer, pour un projet, **où et comment** afficher : quelles pages dans
//! quel module, quels composants dans quelle page. Il **surcharge** le contexte
//! global sans le remplacer. »
//!
//! ## Deux vitesses, pas une
//!
//! | | contexte global | contexte local |
//! |---|---|---|
//! | portée | un groupe de projets | un projet |
//! | décide | **quels** modules | **où** et **comment** |
//! | change | rarement, par proposition validée | à chaque ouverture |
//!
//! La seconde ligne est celle qui compte. Le global doit être stable — c'est ce
//! qui permet de le résoudre une fois et de le garder. Le local est fait pour
//! bouger : le même projet peut légitimement présenter autre chose d'une session
//! à l'autre, parce que son état a changé.
//!
//! > « C'est ce qui rend l'interface dynamique au sens du cadrage — elle suit le
//! > contexte, elle n'est pas un formulaire à trous. »
//!
//! ## La cascade, pour la troisième fois
//!
//! Le socle (`projet_id NULL`) et le projet sont réunis, puis **à code égal, le
//! projet l'emporte**. C'est la mécanique de S23, déjà rejouée pour les vues.
//!
//! Ce qui s'y ajoute ici : `actif`. Un projet peut **retirer** une page du socle
//! et pas seulement la remplacer. Sans cette colonne, le seul moyen serait de
//! déclarer une page sans composant — ce qui marcherait, puisqu'une page vide
//! n'existe pas, mais par accident plutôt que par intention.
//!
//! ## Ce que ce module ne fait pas
//!
//! Il ne choisit **aucune vue**. Un composant est un sujet ; comment le montrer
//! est résolu au moment venu par le graphe. C'est ce qui permet à la même
//! déclaration de produire un diagramme sur une machine capable et un badge
//! ailleurs, sans qu'aucune ligne ne change.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;
use crate::sujet;

/// Une page telle qu'elle est déclarée.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Page {
    pub id: i64,
    pub uid: String,
    pub module_code: String,
    pub code: String,
    pub titre: String,
    pub ordre: i64,
    /// `None` = le socle, tous projets.
    pub projet_id: Option<i64>,
    pub actif: bool,
}

/// Ce qu'il faut pour déclarer une page.
#[derive(Debug, Clone, Deserialize)]
pub struct NouvellePage {
    pub module_code: String,
    pub code: String,
    pub titre: String,
    #[serde(default)]
    pub ordre: i64,
    #[serde(default)]
    pub projet_id: Option<i64>,
}

/// Un composant placé dans une page : un sujet, et son rang.
#[derive(Debug, Clone, Serialize, FromRow, PartialEq)]
pub struct Composant {
    pub module_code: String,
    pub page_code: String,
    pub sujet_code: String,
    pub ordre: i64,
    pub projet_id: Option<i64>,
    pub actif: bool,
}

const CHAMPS_PAGE: &str =
    "id, uid, module_code, code, titre, ordre, projet_id, actif";
const CHAMPS_COMPOSANT: &str =
    "module_code, page_code, sujet_code, ordre, projet_id, actif";

/* ── Pages ───────────────────────────────────────────────────────────────── */

/// Déclare une page, ou corrige celle qui porte ce `(module, code, portée)`.
pub async fn declarer_page(db: &Db, nouvelle: &NouvellePage) -> AppResult<Page> {
    let module = nouvelle.module_code.trim();
    let code = nouvelle.code.trim();
    let titre = nouvelle.titre.trim();

    if code.is_empty() || titre.is_empty() {
        return Err(anyhow::anyhow!("une page demande un code et un titre").into());
    }
    if crate::contexte_global::module(db, module).await?.is_none() {
        return Err(anyhow::anyhow!(
            "module « {module} » absent du catalogue — une page vit dans un module, \
             et un module s'admet en disant quel problème il règle"
        )
        .into());
    }

    sqlx::query(
        "INSERT INTO page_declaree (uid, module_code, code, titre, ordre, projet_id) \
         VALUES (?, ?, ?, ?, ?, ?) \
         ON CONFLICT(module_code, code, COALESCE(projet_id, 0)) DO UPDATE SET \
           titre = excluded.titre, ordre = excluded.ordre, actif = 1, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(module)
    .bind(code)
    .bind(titre)
    .bind(nouvelle.ordre)
    .bind(nouvelle.projet_id)
    .execute(db)
    .await?;

    let page = sqlx::query_as::<_, Page>(&format!(
        "SELECT {CHAMPS_PAGE} FROM page_declaree \
         WHERE module_code = ? AND code = ? AND COALESCE(projet_id, 0) = COALESCE(?, 0)"
    ))
    .bind(module)
    .bind(code)
    .bind(nouvelle.projet_id)
    .fetch_one(db)
    .await?;
    Ok(page)
}

/// Retire une page **pour ce projet**, sans toucher au socle.
///
/// Écrit une ligne de projet inactive : c'est la seule façon de dire « pas
/// celle-là, ici » sans effacer ce qui vaut pour les autres projets.
pub async fn retirer_page(db: &Db, projet_id: i64, module: &str, code: &str) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO page_declaree (uid, module_code, code, titre, ordre, projet_id, actif) \
         VALUES (?, ?, ?, ?, 0, ?, 0) \
         ON CONFLICT(module_code, code, COALESCE(projet_id, 0)) DO UPDATE SET \
           actif = 0, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(module.trim())
    .bind(code.trim())
    .bind(code.trim())
    .bind(projet_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Les pages d'un module **vues depuis un projet**, après cascade.
///
/// Aucune vérification de contenu ici : une page sans composant est rendue.
/// C'est `intra-trois-niveaux` qui décidera qu'elle n'existe pas, et il vaut
/// mieux que cette règle vive à un seul endroit.
pub async fn pages(db: &Db, projet_id: i64, module: &str) -> AppResult<Vec<Page>> {
    let lignes = sqlx::query_as::<_, Page>(&format!(
        "SELECT {CHAMPS_PAGE} FROM page_declaree \
         WHERE module_code = ? AND (projet_id IS NULL OR projet_id = ?) \
         ORDER BY ordre, code"
    ))
    .bind(module.trim())
    .bind(projet_id)
    .fetch_all(db)
    .await?;

    Ok(cascader(lignes, |p| p.code.clone(), |p| p.projet_id, |p| p.actif))
}

/* ── Composants ──────────────────────────────────────────────────────────── */

/// Place un sujet dans une page.
pub async fn poser_composant(
    db: &Db,
    module: &str,
    page: &str,
    sujet_code: &str,
    ordre: i64,
    projet_id: Option<i64>,
) -> AppResult<()> {
    // Le sujet doit exister : une page qui désignerait un sujet inconnu aurait
    // un trou silencieux, exactement le défaut que S58 supprime.
    let sujet = sujet::exiger(db, sujet_code).await?;

    // Et il doit rester **à portée** (`intra-distance-bornee`). Le refus tombe
    // ici — au moment où quelqu'un range — et pas au moment où quelqu'un
    // cherche, sous pression, quand réorganiser coûte le plus cher.
    crate::distance::exiger_a_portee(db, &sujet.code).await?;

    sqlx::query(
        "INSERT INTO page_composant (module_code, page_code, sujet_code, ordre, projet_id) \
         VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT(module_code, page_code, sujet_code, COALESCE(projet_id, 0)) DO UPDATE SET \
           ordre = excluded.ordre, actif = 1",
    )
    .bind(module.trim())
    .bind(page.trim())
    .bind(&sujet.code)
    .bind(ordre)
    .bind(projet_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Retire un composant **pour ce projet**, sans toucher au socle.
pub async fn retirer_composant(
    db: &Db,
    projet_id: i64,
    module: &str,
    page: &str,
    sujet_code: &str,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO page_composant (module_code, page_code, sujet_code, ordre, projet_id, actif) \
         VALUES (?, ?, ?, 0, ?, 0) \
         ON CONFLICT(module_code, page_code, sujet_code, COALESCE(projet_id, 0)) DO UPDATE SET \
           actif = 0",
    )
    .bind(module.trim())
    .bind(page.trim())
    .bind(sujet_code.trim())
    .bind(projet_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Les composants d'une page **vus depuis un projet**, après cascade.
pub async fn composants(
    db: &Db,
    projet_id: i64,
    module: &str,
    page: &str,
) -> AppResult<Vec<Composant>> {
    let lignes = sqlx::query_as::<_, Composant>(&format!(
        "SELECT {CHAMPS_COMPOSANT} FROM page_composant \
         WHERE module_code = ? AND page_code = ? AND (projet_id IS NULL OR projet_id = ?) \
         ORDER BY ordre, sujet_code"
    ))
    .bind(module.trim())
    .bind(page.trim())
    .bind(projet_id)
    .fetch_all(db)
    .await?;

    Ok(cascader(
        lignes,
        |c| c.sujet_code.clone(),
        |c| c.projet_id,
        |c| c.actif,
    ))
}

/* ── La cascade, en un seul exemplaire ───────────────────────────────────── */

/// Réunit socle et projet, garde la ligne du projet à clé égale, puis écarte
/// l'inactif.
///
/// Générique parce que la règle est **la même** pour les pages et pour les
/// composants. L'écrire deux fois donnerait deux cascades qui finiraient par
/// diverger — le raisonnement de `intra-ordre-partage`, appliqué ici aussi.
fn cascader<T: Clone>(
    lignes: Vec<T>,
    cle: impl Fn(&T) -> String,
    portee: impl Fn(&T) -> Option<i64>,
    actif: impl Fn(&T) -> bool,
) -> Vec<T> {
    let du_projet: std::collections::HashSet<String> = lignes
        .iter()
        .filter(|l| portee(l).is_some())
        .map(&cle)
        .collect();

    lignes
        .into_iter()
        .filter(|l| portee(l).is_some() || !du_projet.contains(&cle(l)))
        .filter(&actif)
        .collect()
}
