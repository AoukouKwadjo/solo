//! La recette — tâche d'idéation `archi-recette`.
//!
//! « Formaliser un enchaînement nommé qui énumère à l'avance ce dont il a besoin
//! et ce qu'il produit. C'est ce qui rend l'absence d'une information
//! **constatable par simple comparaison**, sans qu'aucune compréhension
//! n'intervienne. »
//!
//! ## Décider devient comparer
//!
//! C'est le point de bascule de toute la couche décision, et il tient en une
//! soustraction :
//!
//! ```text
//! exigé par la recette  −  connu du projet  =  ce qui manque
//! ```
//!
//! Aucune analyse, aucun modèle, aucune inférence. Deux listes de codes et une
//! différence — ce qui explique que Solo puisse « décider sans comprendre ».
//!
//! ## Quatre refus à l'écriture
//!
//! Une recette est refusée si :
//!
//! 1. son **produit** ne désigne pas un concept déclaré — elle serait invisible
//!    à l'arbitrage, donc silencieusement inutile ;
//! 2. l'un de ses **ingrédients** non plus (`archi-concept-vocabulaire`) ;
//! 3. une **étape** nomme un verbe qui n'existe pas — sans ce refus, la colonne
//!    `verbe` serait un chemin de données vers l'exécution de n'importe quoi
//!    (`archi-registre-verbes`) ;
//! 4. elle crée un **cycle** ou une chaîne de composition trop longue
//!    (`archi-escalier-garde`).
//!
//! Tous **à l'écriture**, jamais en surprise d'exécution.
//!
//! ## Ce que ce module ne fait toujours pas
//!
//! Il **n'exécute pas**. Une recette déclare son enchaînement ; le faire tourner
//! demande le runner, qui vit dans l'agent — le cœur ne lance pas de processus,
//! et c'est ce qui lui permettra un jour de compiler pour le navigateur.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Une recette telle qu'elle est déclarée.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Recette {
    pub id: i64,
    pub uid: String,
    pub code: String,
    pub libelle: Option<String>,
    pub description: Option<String>,
    /// Le concept que cette recette sait produire.
    pub produit: String,
    /// Sa classe d'opération (`archi-classe-operation`) : c'est elle qui décide
    /// du **régime** — bloquer l'écran ou partir en file — **avant** d'exécuter.
    pub classe: String,
    pub actif: i64,
}

/// Un ingrédient exigé.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ingredient {
    pub concept: String,
    /// Un ingrédient facultatif se constate absent sans empêcher de commencer.
    #[serde(default = "vrai")]
    pub requis: bool,
    #[serde(default)]
    pub ordre: i64,
}

fn vrai() -> bool {
    true
}

/// Une étape de l'enchaînement : un **verbe** du registre fermé, et ses
/// arguments.
///
/// Les arguments sont opaques au cœur — seul celui qui exécute le verbe sait les
/// lire. Le cœur, lui, ne garantit qu'une chose, mais elle est décisive : le
/// verbe nommé existe (`archi-registre-verbes`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Etape {
    pub verbe: String,
    #[serde(default)]
    pub arguments: serde_json::Value,
    #[serde(default)]
    pub ordre: i64,
}

/// Ce qu'il faut fournir pour déclarer une recette.
#[derive(Debug, Clone, Deserialize)]
pub struct NouvelleRecette {
    pub code: String,
    #[serde(default)]
    pub libelle: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    pub produit: String,
    #[serde(default)]
    pub ingredients: Vec<Ingredient>,
    /// L'enchaînement. Facultatif : une recette peut se déclarer avant d'être
    /// écrite, et son état se constate quand même.
    #[serde(default)]
    pub etapes: Vec<Etape>,
    /// **Obligatoire** : `immediat`, `court` ou `long`. Le défaut de serde est
    /// la chaîne vide, refusée par `operation::exiger` avec un message qui
    /// explique pourquoi — « sans classe, refus au registre ».
    #[serde(default)]
    pub classe: String,
}

/// Une recette, ce qu'elle exige, et ce qu'elle enchaîne.
#[derive(Debug, Clone, Serialize)]
pub struct RecetteComplete {
    #[serde(flatten)]
    pub recette: Recette,
    pub ingredients: Vec<Ingredient>,
    pub etapes: Vec<Etape>,
}

/// Le constat, pour un projet donné. Aucune interprétation : trois listes de
/// codes et un booléen qui en découle.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Etat {
    pub recette: String,
    pub produit: String,
    /// Ingrédients dont la valeur est connue.
    pub presents: Vec<String>,
    /// Ingrédients **requis** dont la valeur manque : ce qui empêche.
    pub manquants: Vec<String>,
    /// Ingrédients facultatifs manquants : ce qui appauvrit, sans empêcher.
    pub manquants_facultatifs: Vec<String>,
    /// Rien de requis ne manque.
    pub prete: bool,
    /// Le produit est déjà connu pour ce projet — exécuter serait repayer.
    pub produit_connu: bool,
    /// Ingrédients dont une valeur existe mais a **périmé**
    /// (`archi-fraicheur`) : ils comptent comme manquants, et on le dit. La
    /// péremption est **présentée**, pas subie — sans cette liste, un ingrédient
    /// passerait de « présent » à « manquant » sans explication.
    pub perimes: Vec<String>,
}

/// Déclare (ou redéclare) une recette et ses ingrédients.
///
/// Redéclarer **remplace** les ingrédients : une déclaration dit ce qui est, pas
/// ce qu'on ajoute. Sans cela, corriger une recette laisserait derrière soi
/// l'exigence qu'on croyait avoir retirée.
pub async fn declarer(db: &Db, nouvelle: &NouvelleRecette) -> AppResult<RecetteComplete> {
    let code = nouvelle.code.trim();
    if !crate::concept::forme_code_valide(code) {
        return Err(anyhow::anyhow!(
            "code de recette invalide : « {code} ». Attendu : minuscules, chiffres, \
             séparés par « - » ou « . » (ex. « fiche-projet »)."
        )
        .into());
    }

    // Refus à l'écriture : produit et ingrédients en vocabulaire contrôlé. Une
    // recette qui vise un code inventé n'est pas fausse plus tard, elle est
    // introuvable tout de suite.
    let produit = nouvelle.produit.trim();
    let mut vises: Vec<&str> = vec![produit];
    vises.extend(nouvelle.ingredients.iter().map(|i| i.concept.trim()));
    crate::concept::exiger(db, &vises).await?;

    // Deuxième frontière : une déclaration **compose** des verbes, elle n'en
    // invente jamais (`archi-registre-verbes`). Sans ce refus, la colonne
    // `verbe` serait un chemin de données vers l'exécution de n'importe quoi.
    let verbes: Vec<&str> = nouvelle.etapes.iter().map(|e| e.verbe.trim()).collect();
    crate::verbe::exiger(&verbes)?;

    // Quatrième frontière : la composition doit rester bornée
    // (`archi-escalier-garde`). Vérifiée **avant** l'écriture, sur les
    // ingrédients annoncés — sinon il faudrait écrire puis défaire.
    let ingredients: Vec<String> = nouvelle
        .ingredients
        .iter()
        .map(|i| i.concept.trim().to_string())
        .collect();
    crate::composition::exiger_bornee_depuis(db, code, Some(&ingredients)).await?;

    // Cinquième frontière : sans classe, rien ne peut décider si l'opération
    // doit bloquer l'écran ou partir en file (`archi-classe-operation`).
    let classe = crate::operation::exiger(&nouvelle.classe)?;

    sqlx::query(
        "INSERT INTO recette (uid, code, libelle, description, produit, classe) \
         VALUES (?, ?, ?, ?, ?, ?) \
         ON CONFLICT(code) DO UPDATE SET \
           libelle = excluded.libelle, description = excluded.description, \
           produit = excluded.produit, classe = excluded.classe, actif = 1, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(code)
    .bind(&nouvelle.libelle)
    .bind(&nouvelle.description)
    .bind(produit)
    .bind(classe.code)
    .execute(db)
    .await?;

    let id: i64 = sqlx::query_scalar("SELECT id FROM recette WHERE code = ?")
        .bind(code)
        .fetch_one(db)
        .await?;

    sqlx::query("DELETE FROM recette_ingredient WHERE recette_id = ?")
        .bind(id)
        .execute(db)
        .await?;
    for (rang, ing) in nouvelle.ingredients.iter().enumerate() {
        sqlx::query(
            "INSERT INTO recette_ingredient (recette_id, concept, requis, ordre) \
             VALUES (?, ?, ?, ?)",
        )
        .bind(id)
        .bind(ing.concept.trim())
        .bind(i64::from(ing.requis))
        .bind(if ing.ordre != 0 { ing.ordre } else { rang as i64 })
        .execute(db)
        .await?;
    }

    // L'enchaînement suit la même règle que les ingrédients : redéclarer
    // remplace. L'ordre vient de la position, sauf s'il est donné.
    sqlx::query("DELETE FROM recette_etape WHERE recette_id = ?")
        .bind(id)
        .execute(db)
        .await?;
    for (rang, etape) in nouvelle.etapes.iter().enumerate() {
        sqlx::query(
            "INSERT INTO recette_etape (recette_id, ordre, verbe, arguments) \
             VALUES (?, ?, ?, ?)",
        )
        .bind(id)
        .bind(if etape.ordre != 0 {
            etape.ordre
        } else {
            rang as i64
        })
        .bind(etape.verbe.trim())
        .bind(etape.arguments.to_string())
        .execute(db)
        .await?;
    }

    obtenir(db, code)
        .await?
        .ok_or_else(|| anyhow::anyhow!("recette introuvable après déclaration").into())
}

/// Une recette et ses ingrédients, `None` si elle n'existe pas.
pub async fn obtenir(db: &Db, code: &str) -> AppResult<Option<RecetteComplete>> {
    let recette = sqlx::query_as::<_, Recette>(
        "SELECT id, uid, code, libelle, description, produit, classe, actif FROM recette WHERE code = ?",
    )
    .bind(code.trim())
    .fetch_optional(db)
    .await?;
    let Some(recette) = recette else {
        return Ok(None);
    };
    let ingredients = ingredients_de(db, recette.id).await?;
    let etapes = etapes_de(db, recette.id).await?;
    Ok(Some(RecetteComplete {
        recette,
        ingredients,
        etapes,
    }))
}

/// Les étapes d'une recette, dans l'ordre déclaré.
async fn etapes_de(db: &Db, recette_id: i64) -> AppResult<Vec<Etape>> {
    let lignes: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT verbe, arguments, ordre FROM recette_etape WHERE recette_id = ? ORDER BY ordre",
    )
    .bind(recette_id)
    .fetch_all(db)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|(verbe, arguments, ordre)| Etape {
            verbe,
            arguments: serde_json::from_str(&arguments).unwrap_or(serde_json::Value::Null),
            ordre,
        })
        .collect())
}

async fn ingredients_de(db: &Db, recette_id: i64) -> AppResult<Vec<Ingredient>> {
    let lignes: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT concept, requis, ordre FROM recette_ingredient WHERE recette_id = ? \
         ORDER BY ordre, concept",
    )
    .bind(recette_id)
    .fetch_all(db)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|(concept, requis, ordre)| Ingredient {
            concept,
            requis: requis != 0,
            ordre,
        })
        .collect())
}

/// Les recettes actives, dans l'ordre alphabétique de leur code.
pub async fn lister(db: &Db) -> AppResult<Vec<RecetteComplete>> {
    let recettes = sqlx::query_as::<_, Recette>(
        "SELECT id, uid, code, libelle, description, produit, classe, actif FROM recette \
         WHERE actif = 1 ORDER BY code",
    )
    .fetch_all(db)
    .await?;
    let mut sortie = Vec::with_capacity(recettes.len());
    for recette in recettes {
        let ingredients = ingredients_de(db, recette.id).await?;
        let etapes = etapes_de(db, recette.id).await?;
        sortie.push(RecetteComplete {
            recette,
            ingredients,
            etapes,
        });
    }
    Ok(sortie)
}

/// Désactive une recette (les déclarations qui s'y réfèrent restent lisibles).
pub async fn retirer(db: &Db, code: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE recette SET actif = 0, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE code = ?",
    )
    .bind(code.trim())
    .execute(db)
    .await?;
    Ok(())
}

/// **La comparaison.** Ce qui manque à cette recette pour ce projet.
///
/// Une soustraction entre deux listes de codes : rien d'autre n'est consulté,
/// rien n'est interprété. C'est ce qui rend le constat reproductible — mêmes
/// déclarations, même mémoire, même verdict, toujours.
pub async fn etat(db: &Db, projet_id: i64, code: &str) -> AppResult<Etat> {
    let complete = obtenir(db, code)
        .await?
        .ok_or_else(|| anyhow::anyhow!("recette inconnue : « {} »", code.trim()))?;

    // Un ingrédient périmé est traité **exactement** comme absent
    // (`archi-fraicheur`) — c'est ce qui relance le circuit des fournisseurs.
    let connus = crate::fraicheur::concepts_frais(db, projet_id).await?;
    let connu = |c: &str| connus.iter().any(|k| k == c);
    let perimes: Vec<String> = crate::fraicheur::perimes(db, projet_id)
        .await?
        .into_iter()
        .map(|p| p.concept)
        .collect();

    let mut presents = Vec::new();
    let mut manquants = Vec::new();
    let mut manquants_facultatifs = Vec::new();
    let mut perimes_exiges = Vec::new();
    for ing in &complete.ingredients {
        if perimes.contains(&ing.concept) {
            perimes_exiges.push(ing.concept.clone());
        }
        if connu(&ing.concept) {
            presents.push(ing.concept.clone());
        } else if ing.requis {
            manquants.push(ing.concept.clone());
        } else {
            manquants_facultatifs.push(ing.concept.clone());
        }
    }

    Ok(Etat {
        recette: complete.recette.code.clone(),
        produit_connu: connu(&complete.recette.produit),
        produit: complete.recette.produit.clone(),
        prete: manquants.is_empty(),
        presents,
        manquants,
        manquants_facultatifs,
        perimes: perimes_exiges,
    })
}

/// Les recettes qui savent produire ce concept.
///
/// C'est le crochet auquel l'arbitrage viendra s'accrocher
/// (`archi-recette-fournisseur`) : quand un ingrédient manque, une recette qui
/// le produit devient un fournisseur possible. La fonction est ici parce que
/// c'est une question posée aux recettes, pas parce que l'arbitrage existe.
pub async fn productrices_de(db: &Db, concept: &str) -> AppResult<Vec<RecetteComplete>> {
    let recettes = sqlx::query_as::<_, Recette>(
        "SELECT id, uid, code, libelle, description, produit, classe, actif FROM recette \
         WHERE produit = ? AND actif = 1 ORDER BY code",
    )
    .bind(concept.trim())
    .fetch_all(db)
    .await?;
    let mut sortie = Vec::with_capacity(recettes.len());
    for recette in recettes {
        let ingredients = ingredients_de(db, recette.id).await?;
        let etapes = etapes_de(db, recette.id).await?;
        sortie.push(RecetteComplete {
            recette,
            ingredients,
            etapes,
        });
    }
    Ok(sortie)
}
