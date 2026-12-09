//! L'impasse devient une instruction — tâche d'idéation `archi-prompt`.
//!
//! « Lorsqu'aucun fournisseur déterministe ne peut livrer un ingrédient,
//! assembler le contexte disponible et le présenter comme une **instruction
//! prête à l'emploi**. Une impasse devient une action utile, et le résultat
//! obtenu est **réécrit en mémoire**. »
//!
//! ## Où s'arrête Solo, et où commence Claude
//!
//! Solo n'embarque pas d'IA. Ce module ne « rédige » rien : il **assemble** —
//! ce qu'on sait, ce qu'on cherche, et le format attendu en retour. Le texte
//! produit est une pure fonction de la base ; deux appels identiques donnent le
//! même caractère au même endroit, ce qu'un test vérifie.
//!
//! ## Le retour est un format, pas une compréhension
//!
//! C'est la décision 9 du projet : *« la compréhension vient du **format
//! contractuel**, pas d'IA dans Solo »*. L'instruction déclare donc elle-même
//! comment répondre —
//!
//! ```text
//! concept = valeur
//! ```
//!
//! — et [`ranger`] relit ces lignes. Une ligne dont le concept n'est pas déclaré
//! n'entre pas et **laisse une trace** (`archi-id-validation`) : c'est le seul
//! moyen de savoir qu'une réponse a été perdue en route.
//!
//! ## Ce n'est pas un fournisseur de plus
//!
//! Une impasse reste une impasse : personne n'a déclaré savoir livrer cet
//! ingrédient. L'instruction ne prétend pas le contraire — elle rend la main, en
//! donnant tout ce qu'il faut pour que la réponse revienne rangeable.

use serde::Serialize;

use crate::db::Db;
use crate::error::AppResult;
use crate::fournisseur::{Moment, Plan};

/// Origine notée en mémoire pour une valeur revenue par une instruction.
pub const ORIGINE: &str = "prompt";

/// Genre d'anomalie : une ligne de réponse qu'on n'a pas su ranger.
pub const REPONSE_HORS_VOCABULAIRE: &str = "reponse-hors-vocabulaire";

/// Une instruction prête à l'emploi, et ce qu'elle vise.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Prompt {
    /// Le texte, à copier tel quel dans un outil qui sait rédiger.
    pub texte: String,
    /// Les concepts attendus en retour — la liste que [`ranger`] acceptera.
    pub vises: Vec<String>,
    /// La recette à l'origine de la demande.
    pub recette: String,
}

/// Assemble l'instruction correspondant aux **impasses** d'un plan.
///
/// Rien n'est demandé pour ce qu'une voie déclarée sait livrer : ce serait
/// contourner l'arbitrage par la porte de derrière. L'instruction ne couvre que
/// ce que personne n'a déclaré savoir faire.
pub async fn fabriquer(db: &Db, projet_id: i64, plan: &Plan) -> AppResult<Prompt> {
    let (nom, chemin): (String, String) =
        sqlx::query_as("SELECT nom, chemin FROM projet WHERE id = ?")
            .bind(projet_id)
            .fetch_one(db)
            .await?;

    let connues = crate::memoire::lister(db, projet_id).await?;
    let mut texte = String::new();

    texte.push_str(&format!("Projet : {nom}\nEmplacement : {chemin}\n"));
    texte.push_str(&format!(
        "Objectif : produire « {} » (recette « {} »).\n\n",
        plan.produit, plan.recette
    ));

    texte.push_str("Ce qui est déjà connu :\n");
    if connues.is_empty() {
        texte.push_str("- (rien)\n");
    } else {
        for v in &connues {
            texte.push_str(&format!("- {} = {}\n", v.concept, v.valeur));
        }
    }

    texte.push_str("\nCe qui manque, et qu'aucune voie déclarée ne sait livrer :\n");
    for concept in &plan.impasses {
        texte.push_str(&format!("- {concept}\n"));
    }

    // Le format de retour est déclaré **dans** l'instruction : c'est lui qui
    // rend la réponse rangeable sans rien comprendre.
    texte.push_str(
        "\nRéponds en une ligne par information, exactement au format :\n\
         concept = valeur\n\
         Sans commentaire ni ponctuation autour. Une information que tu ne peux pas \
         établir : omets la ligne plutôt que d'inventer.\n",
    );

    Ok(Prompt {
        texte,
        vises: plan.impasses.clone(),
        recette: plan.recette.clone(),
    })
}

/// Fabrique l'instruction d'une recette, au moment donné.
pub async fn pour_recette(
    db: &Db,
    projet_id: i64,
    code_recette: &str,
    moment: Moment,
) -> AppResult<Prompt> {
    let plan = crate::fournisseur::plan(db, projet_id, code_recette, moment).await?;
    fabriquer(db, projet_id, &plan).await
}

/// Ce qu'une réponse a produit.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Rangement {
    /// Concepts effectivement écrits en mémoire.
    pub ranges: Vec<String>,
    /// Lignes qu'on n'a pas su ranger — consignées en anomalies.
    pub ignorees: Vec<String>,
}

/// Relit une réponse au format déclaré et **écrit ce qui est rangeable**.
///
/// Deux refus, tous deux tracés plutôt que silencieux :
///
/// - une ligne qui ne suit pas `concept = valeur` ;
/// - un concept que l'instruction ne visait pas — sinon une réponse bavarde
///   pourrait écrire n'importe où en mémoire, ce qui reviendrait à laisser un
///   texte libre décider de l'état du projet.
pub async fn ranger(
    db: &Db,
    projet_id: i64,
    prompt: &Prompt,
    reponse: &str,
) -> AppResult<Rangement> {
    let mut ranges = Vec::new();
    let mut ignorees = Vec::new();

    for ligne in reponse.lines() {
        let ligne = ligne.trim();
        if ligne.is_empty() {
            continue;
        }
        let Some((concept, valeur)) = ligne.split_once('=') else {
            ignorees.push(ligne.to_string());
            continue;
        };
        let concept = concept.trim();
        let valeur = valeur.trim();
        if valeur.is_empty() || !prompt.vises.iter().any(|v| v == concept) {
            ignorees.push(ligne.to_string());
            continue;
        }
        crate::memoire::noter(db, projet_id, concept, valeur, ORIGINE).await?;
        ranges.push(concept.to_string());
    }

    // Ce qui n'entre pas laisse une trace (leçon de S10) : une réponse à moitié
    // rangée sans un mot est exactement le genre de perte qu'on ne remarque
    // qu'au moment où la valeur manque.
    for ligne in &ignorees {
        crate::anomalie::signaler(
            db,
            projet_id,
            REPONSE_HORS_VOCABULAIRE,
            ligne,
            &format!(
                "la réponse à « {} » contient une ligne qui n'a pas pu être rangée : \
                 « {ligne} ». Attendu « concept = valeur », avec un concept parmi : {}.",
                prompt.recette,
                prompt.vises.join(", ")
            ),
        )
        .await?;
    }

    Ok(Rangement { ranges, ignorees })
}
