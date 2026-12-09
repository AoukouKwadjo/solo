//! Les sept états publiés — tâche d'idéation `archi-etats-restitution`.
//!
//! « Exposer explicitement, avec chaque élément rendu, son état parmi **sept
//! valeurs exhaustives** — présent frais, présent périmé, absent résolvable,
//! absent non résolvable, en cours d'obtention, partiellement obtenu, dérivé —
//! accompagné de sa **provenance**. **Aucun état ne se recalcule en aval** : si
//! une vue déduit qu'une valeur est périmée, la frontière est franchie. »
//!
//! ## Pourquoi c'est le cœur qui décide
//!
//! Chaque consommateur qui redéduit un état invente sa propre version de la
//! vérité : l'écran dit « périmé » quand le rapport dit « présent », et personne
//! ne sait lequel a raison. Sept états publiés, calculés **une fois**, ici.
//!
//! C'est aussi ce qui rend l'interface remplaçable : elle affiche un état, elle
//! ne le déduit pas — donc la refaire ne peut pas changer ce que Solo pense.
//!
//! ## L'ordre de résolution, et pourquoi il est ainsi
//!
//! Les sept états sont **exhaustifs et exclusifs** : tout concept en a un, et un
//! seul. L'ordre ci-dessous n'est donc pas un détail, c'est la définition :
//!
//! 1. valeur connue **et périmée** → `present-perime` (S30) ;
//! 2. valeur connue **et dérivée** (recette, calcul, instruction) → `derive` —
//!    dérivé est une **façon** d'être présent, et savoir qu'une valeur a été
//!    calculée plutôt que donnée change ce qu'on en fait ;
//! 3. valeur connue → `present-frais` ;
//! 4. absente, **une question est ouverte** → `en-cours` : quelqu'un est déjà
//!    en train de l'obtenir, la redemander serait du bruit ;
//! 5. absente, une **recette** la produit et cette recette a déjà une partie de
//!    ses ingrédients → `partiellement-obtenu` ;
//! 6. absente, au moins une voie déclarée → `absent-resolvable` ;
//! 7. absente, aucune voie → `absent-non-resolvable`. C'est l'impasse, et c'est
//!    le seul état qui appelle une instruction (`archi-prompt`).

use serde::Serialize;

use crate::db::Db;
use crate::error::AppResult;
use crate::fournisseur::Moment;

/// Les sept états. Exhaustifs : tout concept en a un.
pub const PRESENT_FRAIS: &str = "present-frais";
pub const PRESENT_PERIME: &str = "present-perime";
pub const DERIVE: &str = "derive";
pub const EN_COURS: &str = "en-cours";
pub const PARTIELLEMENT_OBTENU: &str = "partiellement-obtenu";
pub const ABSENT_RESOLVABLE: &str = "absent-resolvable";
pub const ABSENT_NON_RESOLVABLE: &str = "absent-non-resolvable";

/// Les sept, dans l'ordre de résolution — sert de garde d'exhaustivité.
pub const ETATS: &[&str] = &[
    PRESENT_PERIME,
    DERIVE,
    PRESENT_FRAIS,
    EN_COURS,
    PARTIELLEMENT_OBTENU,
    ABSENT_RESOLVABLE,
    ABSENT_NON_RESOLVABLE,
];

/// Origines qui font d'une valeur une valeur **dérivée** : obtenue par un
/// travail, et non donnée par quelqu'un ni lue quelque part.
fn est_derivee(origine: &str) -> bool {
    matches!(origine, "recette" | "calcul" | "prompt")
}

/// L'état d'un concept pour un projet, publié.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct EtatIngredient {
    pub concept: String,
    /// L'un des sept. Jamais recalculé en aval.
    pub etat: String,
    /// D'où vient la valeur (`saisie`, `calcul`, `question`…), ou par quoi elle
    /// **viendrait** si elle est absente (`question`, `recette`…).
    pub provenance: Option<String>,
    /// La phrase qui explique l'état — un état sans raison finit par être
    /// contesté plutôt que lu.
    pub detail: String,
}

/// **Publie l'état** d'un concept pour un projet.
pub async fn etat(db: &Db, projet_id: i64, concept: &str) -> AppResult<EtatIngredient> {
    let concept = concept.trim();

    // 1..3 — la valeur est connue.
    let connue: Option<(String, String)> = sqlx::query_as(
        "SELECT valeur, origine FROM memoire WHERE projet_id = ? AND concept = ?",
    )
    .bind(projet_id)
    .bind(concept)
    .fetch_optional(db)
    .await?;

    if let Some((_valeur, origine)) = connue {
        let perimes = crate::fraicheur::perimes(db, projet_id).await?;
        if let Some(p) = perimes.iter().find(|p| p.concept == concept) {
            return Ok(EtatIngredient {
                concept: concept.into(),
                etat: PRESENT_PERIME.into(),
                provenance: Some(origine),
                detail: p.parce_que.clone(),
            });
        }
        let derivee = est_derivee(&origine);
        return Ok(EtatIngredient {
            concept: concept.into(),
            etat: if derivee { DERIVE } else { PRESENT_FRAIS }.into(),
            detail: if derivee {
                format!("obtenu par « {origine} », pas donné")
            } else {
                format!("connu, entré par « {origine} »")
            },
            provenance: Some(origine),
        });
    }

    // 4 — quelqu'un est déjà en train de l'obtenir.
    let en_cours: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sollicitation \
         WHERE projet_id = ? AND concept = ? AND statut = 'ouverte'",
    )
    .bind(projet_id)
    .bind(concept)
    .fetch_one(db)
    .await?;
    if en_cours > 0 {
        return Ok(EtatIngredient {
            concept: concept.into(),
            etat: EN_COURS.into(),
            provenance: Some("question".into()),
            detail: "une question ouverte l'attend".into(),
        });
    }

    // 5..7 — absent : par quoi pourrait-il venir ?
    let voies = crate::fournisseur::pour(db, projet_id, concept, Moment::default()).await?;
    let Some(premiere) = voies.first() else {
        return Ok(EtatIngredient {
            concept: concept.into(),
            etat: ABSENT_NON_RESOLVABLE.into(),
            provenance: None,
            detail: "aucune voie déclarée ne sait le livrer".into(),
        });
    };

    // 5 — une recette le produit, et elle a déjà une partie de ce qu'il lui faut.
    if let Some(recette) = voies
        .iter()
        .find(|v| v.genre == "recette")
        .and_then(|v| v.cible.clone())
    {
        if let Ok(sous) = crate::recette::etat(db, projet_id, &recette).await {
            if !sous.presents.is_empty() && !sous.prete {
                return Ok(EtatIngredient {
                    concept: concept.into(),
                    etat: PARTIELLEMENT_OBTENU.into(),
                    provenance: Some("recette".into()),
                    detail: format!(
                        "« {recette} » le produit et a déjà {} de ses ingrédients ; il lui \
                         manque {}",
                        sous.presents.len(),
                        sous.manquants.join(", ")
                    ),
                });
            }
        }
    }

    Ok(EtatIngredient {
        concept: concept.into(),
        etat: ABSENT_RESOLVABLE.into(),
        provenance: Some(premiere.genre.clone()),
        detail: format!(
            "absent, mais une voie « {} » sait le livrer (machine {} · attention {})",
            premiere.genre, premiere.cout_machine, premiere.cout_attention
        ),
    })
}

/// L'état de chaque ingrédient d'une recette, publié en une fois.
pub async fn etats_recette(
    db: &Db,
    projet_id: i64,
    code_recette: &str,
) -> AppResult<Vec<EtatIngredient>> {
    let complete = crate::recette::obtenir(db, code_recette)
        .await?
        .ok_or_else(|| anyhow::anyhow!("recette inconnue : « {code_recette} »"))?;
    let mut sortie = Vec::with_capacity(complete.ingredients.len());
    for ing in &complete.ingredients {
        sortie.push(etat(db, projet_id, &ing.concept).await?);
    }
    Ok(sortie)
}

/// L'état de **tous** les concepts déclarés, pour ce projet.
pub async fn etats_projet(db: &Db, projet_id: i64) -> AppResult<Vec<EtatIngredient>> {
    let concepts = crate::registre::codes(db, crate::concept::REGISTRE).await?;
    let mut sortie = Vec::with_capacity(concepts.len());
    for c in concepts {
        sortie.push(etat(db, projet_id, &c).await?);
    }
    Ok(sortie)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_sept_etats_sont_distincts_et_au_nombre_de_sept() {
        let uniques: std::collections::HashSet<&&str> = ETATS.iter().collect();
        assert_eq!(uniques.len(), 7, "sept états, tous distincts");
    }

    #[test]
    fn seules_les_origines_de_travail_sont_derivees() {
        for origine in ["recette", "calcul", "prompt"] {
            assert!(est_derivee(origine), "{origine} devrait être dérivée");
        }
        // Donné par quelqu'un, ou lu quelque part : ce n'est pas dérivé.
        for origine in ["saisie", "question", "scan", "fichier"] {
            assert!(!est_derivee(origine), "{origine} ne devrait pas être dérivée");
        }
    }
}
