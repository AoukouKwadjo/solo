//! La résolution gardée — tâche `intra-resolution-gardee`.
//!
//! « Résoudre le contexte global **une fois** et conserver le résultat ; ne
//! recalculer que le contexte local, à l'ouverture d'un projet ; n'instancier
//! que des feuilles lorsque la sélection change. »
//!
//! ## La vague la moins visible du thème, et la plus importante
//!
//! Sans elle, tout fonctionne — simplement, chaque affichage repaie une
//! résolution de graphe, et l'outil devient inutilisable sur la machine d'un
//! développeur seul.
//!
//! > « Une interface qui délibère à chaque image est inutilisable, quelles que
//! > soient les qualités de sa délibération. »
//!
//! C'est aussi pourquoi la priorité « performance » énoncée en séance n'a reçu
//! **aucun thème** dans le découpage : elle n'est pas un chantier, elle est une
//! conséquence du découpage des contextes. Ce module n'optimise rien ; il range.
//!
//! ## Trois vitesses
//!
//! | ce qui change | fréquence | ce qu'on paie |
//! |---|---|---|
//! | contexte **global** | rarement, par décision humaine | une résolution, gardée |
//! | contexte **local** | à l'ouverture d'un projet | une résolution, oubliée à l'ouverture |
//! | **sélection** | à chaque geste | **rien** |
//!
//! La troisième ligne est un cadeau de `intra-selection-etanche` : la topologie
//! ne dépendant pas de la sélection, **un seul arbre sert toutes les
//! sélections**. La clé de cache ne porte donc aucun critère, et changer de
//! filtre coûte un `instancier` en mémoire — une fonction pure.
//!
//! ## L'invalidation
//!
//! Une empreinte des déclarations, pas une durée. Une durée de validité aurait
//! été plus simple et fausse dans les deux sens : trop courte elle repaie pour
//! rien, trop longue elle sert un écran périmé. Le dépôt a déjà tranché ce débat
//! en S30 — la fraîcheur se déclare **relative à ce dont la valeur dépend**.

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::AppResult;
use crate::densite::Cran;
use crate::graphe::{self, Retenu};
use crate::vue::Moment;

/// À quelle vitesse une résolution est oubliée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Vitesse {
    /// Ne se recalcule pas. Oubliée seulement quand l'organisation change.
    Global,
    /// Se refait à l'ouverture du projet.
    Local,
}

impl Vitesse {
    pub fn code(self) -> &'static str {
        match self {
            Vitesse::Global => "global",
            Vitesse::Local => "local",
        }
    }
}

/// Ce que la garde a rendu, et si elle a fallu recalculer.
#[derive(Debug, Clone, Serialize)]
pub struct Gardee {
    pub arbre: Option<Retenu>,
    /// Vrai si l'arbre vient d'être calculé, faux s'il vient de la garde.
    ///
    /// Rendu plutôt que journalisé : c'est ce qu'un test doit pouvoir constater,
    /// et c'est la seule preuve que la garde sert vraiment à quelque chose.
    pub recalcule: bool,
}

/// La clé d'une résolution de sujet pour un projet.
///
/// Elle porte tout ce qui **change l'arbre** — projet, sujet, moment,
/// capacités — et rien d'autre. Pas de sélection : c'est l'invariant prouvé en
/// S63, et c'est ce qui permet à un arbre de servir tous les filtres.
///
/// Les capacités sont triées : deux clients annonçant les mêmes capacités dans
/// un ordre différent doivent partager la même entrée, sinon la garde se
/// dédoublerait sans qu'on le voie.
pub fn cle_sujet(
    projet_id: i64,
    sujet_code: &str,
    moment: Moment,
    capacites: &[String],
    cran: Cran,
) -> String {
    let mut triees: Vec<&str> = capacites.iter().map(String::as_str).collect();
    triees.sort_unstable();
    format!(
        "p{projet_id}/{}/{}/{}/{}",
        sujet_code.trim(),
        moment.code(),
        cran.code(),
        triees.join("+")
    )
}

/// **L'empreinte des déclarations** qui ont servi au calcul.
///
/// Nombre de lignes et dernière modification, sur les trois tables qui décident
/// d'un arbre : les vues, leurs membres, et le vocabulaire des sujets. Si l'une
/// bouge, tout arbre de ce projet est refait.
///
/// Grossier volontairement : une empreinte fine par sujet coûterait plus cher à
/// calculer que la résolution qu'elle évite. Le mode d'échec est de recalculer
/// pour rien après une déclaration, ce qui arrive rarement et ne coûte qu'une
/// fois.
pub async fn empreinte(db: &Db, projet_id: i64) -> AppResult<String> {
    let (n_vues, maj_vues): (i64, Option<String>) = sqlx::query_as(
        "SELECT COUNT(*), MAX(maj_le) FROM vue \
         WHERE projet_id IS NULL OR projet_id = ?",
    )
    .bind(projet_id)
    .fetch_one(db)
    .await?;

    let n_membres: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM vue_membre")
        .fetch_one(db)
        .await?;

    let (n_sujets, maj_sujets): (i64, Option<String>) =
        sqlx::query_as("SELECT COUNT(*), MAX(maj_le) FROM sujet_presentable")
            .fetch_one(db)
            .await?;

    Ok(format!(
        "v{n_vues}@{}|m{n_membres}|s{n_sujets}@{}",
        maj_vues.unwrap_or_default(),
        maj_sujets.unwrap_or_default()
    ))
}

/// Résout un sujet **en passant par la garde**.
///
/// C'est la seule entrée que la couche haute devrait appeler. `graphe::resoudre`
/// reste publique parce qu'elle a un sens seule et se teste sans base de cache,
/// mais l'appeler directement à chaque affichage est exactement ce que la tâche
/// supprime.
pub async fn resoudre_garde(
    db: &Db,
    projet_id: i64,
    sujet_code: &str,
    moment: Moment,
    capacites: &[String],
) -> AppResult<Gardee> {
    resoudre_garde_au_cran(db, projet_id, sujet_code, moment, capacites, Cran::Plein).await
}

/// La même, à un cran donné de l'échelle de dégradation.
///
/// Le cran entre dans la clé, parce qu'il **change l'arbre** — au même titre que
/// le moment et les capacités, et contrairement à la sélection. Sans lui, une
/// page dégradée servirait l'arbre plein gardé, et la dégradation n'aurait aucun
/// effet visible.
pub async fn resoudre_garde_au_cran(
    db: &Db,
    projet_id: i64,
    sujet_code: &str,
    moment: Moment,
    capacites: &[String],
    cran: Cran,
) -> AppResult<Gardee> {
    let cle = cle_sujet(projet_id, sujet_code, moment, capacites, cran);
    let empreinte_courante = empreinte(db, projet_id).await?;

    if let Some(arbre) = retrouver(db, Vitesse::Local, &cle, &empreinte_courante).await? {
        return Ok(Gardee {
            arbre: Some(arbre),
            recalcule: false,
        });
    }

    let resolution =
        graphe::resoudre_au_cran(db, projet_id, sujet_code, moment, capacites, cran).await?;

    // Un arbre tronqué est gardé comme les autres : le recalculer ne le
    // rallongerait pas, puisque les bornes sont des constantes du binaire.
    if let Some(arbre) = &resolution.retenu {
        garder(db, Vitesse::Local, &cle, arbre, &empreinte_courante).await?;
    }

    Ok(Gardee {
        arbre: resolution.retenu,
        recalcule: true,
    })
}

/// Range un arbre.
pub async fn garder(
    db: &Db,
    vitesse: Vitesse,
    cle: &str,
    arbre: &Retenu,
    empreinte: &str,
) -> AppResult<()> {
    let serialise = serde_json::to_string(arbre)
        .map_err(|e| anyhow::anyhow!("arbre non sérialisable : {e}"))?;

    sqlx::query(
        "INSERT INTO resolution (vitesse, cle, arbre, empreinte) VALUES (?, ?, ?, ?) \
         ON CONFLICT(vitesse, cle) DO UPDATE SET \
           arbre = excluded.arbre, empreinte = excluded.empreinte, \
           calcule_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(vitesse.code())
    .bind(cle)
    .bind(serialise)
    .bind(empreinte)
    .execute(db)
    .await?;
    Ok(())
}

/// Retrouve un arbre, **si l'empreinte correspond toujours**.
///
/// Une empreinte différente ne rend pas l'erreur : elle rend `None`. Une garde
/// périmée n'est pas une panne, c'est un travail à refaire.
pub async fn retrouver(
    db: &Db,
    vitesse: Vitesse,
    cle: &str,
    empreinte: &str,
) -> AppResult<Option<Retenu>> {
    let ligne: Option<String> = sqlx::query_scalar(
        "SELECT arbre FROM resolution WHERE vitesse = ? AND cle = ? AND empreinte = ?",
    )
    .bind(vitesse.code())
    .bind(cle)
    .bind(empreinte)
    .fetch_optional(db)
    .await?;

    match ligne {
        None => Ok(None),
        // Un arbre illisible — schéma changé entre deux versions — se traite
        // comme une garde absente. Échouer ici transformerait une amélioration
        // de performance en panne au démarrage.
        Some(json) => Ok(serde_json::from_str(&json).ok()),
    }
}

/// **Oublie ce qui se refait à l'ouverture d'un projet.**
///
/// C'est la deuxième vitesse, et elle est appelée à un seul endroit : quand un
/// projet s'ouvre. Le global, lui, n'est pas touché.
pub async fn ouvrir_projet(db: &Db, projet_id: i64) -> AppResult<u64> {
    let effet = sqlx::query("DELETE FROM resolution WHERE vitesse = 'local' AND cle LIKE ?")
        .bind(format!("p{projet_id}/%"))
        .execute(db)
        .await?;
    Ok(effet.rows_affected())
}

/// Oublie **tout**, global compris. Réservé au changement d'organisation.
///
/// Une proposition acceptée (`intra-proposition-portee`) est le seul geste qui
/// devrait l'appeler : c'est le seul qui change ce que le global décide.
pub async fn oublier_tout(db: &Db) -> AppResult<u64> {
    let effet = sqlx::query("DELETE FROM resolution").execute(db).await?;
    Ok(effet.rows_affected())
}
