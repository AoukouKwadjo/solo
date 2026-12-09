//! Les déclencheurs déclarés — tâche d'idéation `archi-declencheur`.
//!
//! « Déclarer **en donnée** une condition et la recette qu'elle lance. Ajouter
//! « le marketing recadre quand la cible bouge » devient **une ligne**, sans
//! qu'aucun domaine n'ait besoin de code ni ne surveille quoi que ce soit. »
//!
//! ## La consolidation, et ce qu'elle évite
//!
//! Sans elle, chaque domaine surveille ce qui l'intéresse : le marketing regarde
//! si la cible a bougé, la documentation si l'API a changé, la CI si le build a
//! cassé. Trois surveillances à écrire, à tester et à maintenir, qui font trois
//! fois le même travail.
//!
//! Ici, chacun **déclare** ce qui doit le réveiller, et un seul mécanisme
//! observe. L'orchestrateur ne mentionnera jamais un domaine — s'il devait le
//! faire, c'est que la consolidation aurait échoué (le workflow du thème pose
//! exactement cette question comme point de contrôle).
//!
//! ## Vocabulaire fermé, pour une raison différente des verbes
//!
//! Les conditions vivent dans un tableau `const`, comme les verbes (S18) — mais
//! le motif n'est pas le même. Pour les verbes, c'était la **sécurité** : une
//! donnée ne doit pas devenir du code exécutable. Ici, c'est le **silence** :
//! une condition qu'aucun code ne sait évaluer serait une déclaration acceptée
//! qui ne se déclencherait jamais, sans que rien ne le signale.
//!
//! ## Ce que cette tâche ne fait pas
//!
//! Elle **n'exécute pas** la recette quand la condition est vraie. Évaluer et
//! agir sont deux gestes, et le second suppose un observateur qui tourne —
//! c'est `archi-orchestrateur-journal`, qui dépend du journal. Ici : déclarer, et
//! **constater** ce qui est satisfait maintenant.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Une condition observable.
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct Condition {
    pub code: &'static str,
    /// Ce que `sujet` désigne pour cette condition.
    pub sujet: &'static str,
    pub description: &'static str,
}

/// **Le vocabulaire des conditions.** S'allonge par une compilation.
///
/// Chacune est une **comparaison d'état**, calculable maintenant et sans
/// interprétation — la même discipline que la recette : on compare, on ne
/// comprend pas.
pub const CONDITIONS: &[Condition] = &[
    Condition {
        code: "recette-prete",
        sujet: "code de recette",
        description: "Cette recette a tout ce qu'il lui faut pour être déroulée.",
    },
    Condition {
        code: "concept-connu",
        sujet: "concept",
        description: "Une valeur est connue pour ce concept.",
    },
    Condition {
        code: "concept-inconnu",
        sujet: "concept",
        description: "Aucune valeur n'est connue pour ce concept.",
    },
    Condition {
        code: "anomalie-presente",
        sujet: "genre d'anomalie",
        description: "Au moins une anomalie de ce genre est consignée pour le projet.",
    },
];

/// La condition portant ce code.
pub fn condition(code: &str) -> Option<&'static Condition> {
    CONDITIONS.iter().find(|c| c.code == code.trim())
}

/// Un déclencheur tel qu'il est déclaré.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Declencheur {
    pub id: i64,
    pub uid: String,
    pub code: String,
    pub libelle: Option<String>,
    pub condition: String,
    pub sujet: String,
    pub recette: String,
    pub actif: i64,
}

/// Ce qu'il faut fournir pour déclarer un déclencheur.
#[derive(Debug, Clone, Deserialize)]
pub struct NouveauDeclencheur {
    pub code: String,
    #[serde(default)]
    pub libelle: Option<String>,
    pub condition: String,
    pub sujet: String,
    pub recette: String,
}

/// Déclare (ou corrige) un déclencheur.
///
/// Trois refus à l'écriture, chacun contre un silence : un code mal formé, une
/// condition qu'on ne saurait pas évaluer, une recette qui n'existe pas. Les
/// trois ne se remarqueraient qu'au moment où le déclencheur devrait partir —
/// c'est-à-dire jamais, puisqu'il ne partirait pas.
pub async fn declarer(db: &Db, nouveau: &NouveauDeclencheur) -> AppResult<Declencheur> {
    let code = nouveau.code.trim();
    if !crate::concept::forme_code_valide(code) {
        return Err(anyhow::anyhow!(
            "code de déclencheur invalide : « {code} ». Attendu : minuscules, chiffres, \
             séparés par « - » ou « . »."
        )
        .into());
    }

    let condition_code = nouveau.condition.trim();
    let Some(condition) = condition(condition_code) else {
        let connues: Vec<&str> = CONDITIONS.iter().map(|c| c.code).collect();
        return Err(anyhow::anyhow!(
            "condition inconnue : « {condition_code} ». Conditions observables : {}. \
             En ajouter une demande une modification du cœur, relue et compilée — sinon \
             elle serait acceptée et ne se déclencherait jamais.",
            connues.join(", ")
        )
        .into());
    };

    let recette = nouveau.recette.trim();
    if crate::recette::obtenir(db, recette).await?.is_none() {
        return Err(anyhow::anyhow!(
            "« {recette} » n'est pas une recette connue : ce déclencheur ne pourrait rien \
             lancer. Déclare la recette d'abord."
        )
        .into());
    }

    let sujet = nouveau.sujet.trim();
    if sujet.is_empty() {
        return Err(anyhow::anyhow!(
            "la condition « {condition_code} » porte sur {} : le sujet est obligatoire.",
            condition.sujet
        )
        .into());
    }

    sqlx::query(
        "INSERT INTO declencheur (uid, code, libelle, condition, sujet, recette) \
         VALUES (?, ?, ?, ?, ?, ?) \
         ON CONFLICT(code) DO UPDATE SET \
           libelle = excluded.libelle, condition = excluded.condition, \
           sujet = excluded.sujet, recette = excluded.recette, actif = 1, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(code)
    .bind(&nouveau.libelle)
    .bind(condition_code)
    .bind(sujet)
    .bind(recette)
    .execute(db)
    .await?;

    obtenir(db, code)
        .await?
        .ok_or_else(|| anyhow::anyhow!("déclencheur introuvable après déclaration").into())
}

/// Un déclencheur par son code.
pub async fn obtenir(db: &Db, code: &str) -> AppResult<Option<Declencheur>> {
    let ligne = sqlx::query_as::<_, Declencheur>(
        "SELECT id, uid, code, libelle, condition, sujet, recette, actif \
         FROM declencheur WHERE code = ?",
    )
    .bind(code.trim())
    .fetch_optional(db)
    .await?;
    Ok(ligne)
}

/// Les déclencheurs actifs.
pub async fn lister(db: &Db) -> AppResult<Vec<Declencheur>> {
    let lignes = sqlx::query_as::<_, Declencheur>(
        "SELECT id, uid, code, libelle, condition, sujet, recette, actif \
         FROM declencheur WHERE actif = 1 ORDER BY code",
    )
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Désactive un déclencheur (on ne supprime pas : voir `archi-analyse-impact`).
pub async fn retirer(db: &Db, code: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE declencheur SET actif = 0, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE code = ?",
    )
    .bind(code.trim())
    .execute(db)
    .await?;
    Ok(())
}

/// Un déclencheur dont la condition est vraie **maintenant**, pour ce projet.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Declenchement {
    pub declencheur: String,
    pub recette: String,
    /// Pourquoi il est satisfait — la phrase qu'on veut lire dans un journal.
    pub parce_que: String,
}

/// Cette condition est-elle vraie pour ce projet ? Rend le « parce que » si oui.
///
/// **Publique depuis S60** : l'opportunité d'une vue (`intra-vue-moment`) se
/// pose exactement la même question — « l'état du projet rend-il ce moment
/// opportun ? ». En écrire un second évaluateur donnerait deux vocabulaires de
/// conditions qui divergeraient sans que rien ne le signale ; c'est la leçon
/// déjà tirée sur la règle d'ordre (`intra-ordre-partage`).
pub async fn satisfaite(
    db: &Db,
    projet_id: i64,
    condition: &str,
    sujet: &str,
) -> AppResult<Option<String>> {
    Ok(match condition {
        "recette-prete" => {
            // Une recette inconnue ne rend pas la condition fausse : elle rend
            // le constat impossible, et c'est différent. On le laisse remonter.
            let etat = crate::recette::etat(db, projet_id, sujet).await?;
            etat.prete
                .then(|| format!("la recette « {sujet} » a tout ce qu'il lui faut"))
        }
        "concept-connu" => crate::memoire::lire(db, projet_id, sujet)
            .await?
            .map(|_| format!("« {sujet} » est connu pour ce projet")),
        "concept-inconnu" => crate::memoire::lire(db, projet_id, sujet)
            .await?
            .is_none()
            .then(|| format!("« {sujet} » n'est toujours pas connu")),
        "anomalie-presente" => {
            let n: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM anomalie WHERE projet_id = ? AND genre = ?",
            )
            .bind(projet_id)
            .bind(sujet)
            .fetch_one(db)
            .await?;
            (n > 0).then(|| format!("{n} anomalie(s) « {sujet} » consignée(s)"))
        }
        autre => {
            // Impossible par construction (le vocabulaire est vérifié à
            // l'écriture), sauf si une ligne a été écrite hors de l'API.
            return Err(anyhow::anyhow!(
                "condition « {autre} » sans évaluateur : cette ligne n'est pas passée par \
                 la déclaration."
            )
            .into());
        }
    })
}

/// **Ce qui est satisfait maintenant**, pour ce projet.
///
/// Évalue, et n'exécute rien : agir suppose un observateur qui tourne, et c'est
/// une autre tâche (`archi-orchestrateur-journal`). Rendre le constat séparément
/// permet de le regarder — et de le tester — avant que quoi que ce soit ne parte
/// tout seul.
pub async fn evaluer(db: &Db, projet_id: i64) -> AppResult<Vec<Declenchement>> {
    let mut satisfaits = Vec::new();
    for d in lister(db).await? {
        if let Some(parce_que) = satisfaite(db, projet_id, &d.condition, &d.sujet).await? {
            satisfaits.push(Declenchement {
                declencheur: d.code,
                recette: d.recette,
                parce_que,
            });
        }
    }
    Ok(satisfaits)
}
