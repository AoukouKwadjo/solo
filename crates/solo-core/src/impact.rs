//! Savoir ce qu'on casse avant de le casser — tâche `archi-analyse-impact`.
//!
//! « Répondre **par parcours du graphe** à la seule question qui compte avant de
//! toucher à une déclaration : **combien** d'autres en dépendent, et
//! **lesquelles**. C'est ce qui rend une suppression envisageable au lieu d'être
//! repoussée indéfiniment par prudence. »
//!
//! ## Le problème, tel que l'Ishikawa le pose
//!
//! `archi-derive-declarative` range « **Peur de supprimer** » parmi les causes
//! d'accumulation, avec un seul enfant : *« sans analyse d'impact, retirer paraît
//! risqué »*. Le résultat est connu — rien ne meurt, la couche déclarative
//! grossit, et plus personne n'ose y toucher.
//!
//! Ce module ne protège de rien : **il informe**. C'est délibéré. Un refus de
//! supprimer ajouterait une prudence de plus à celle qui bloque déjà ; une
//! réponse chiffrée transforme « je n'ose pas » en « je sais ce que ça coûte ».
//!
//! ## Trois sujets, un seul parcours
//!
//! Un **concept**, une **recette** ou un **verbe** : dans les trois cas, on
//! interroge le même graphe de déclarations, sous trois angles. Les valeurs en
//! mémoire comptent aussi — supprimer un concept rend illisibles les valeurs
//! rangées sous lui.

use serde::Serialize;

use crate::db::Db;
use crate::error::AppResult;

/// Genres de sujets qu'on peut interroger.
pub const CONCEPT: &str = "concept";
pub const RECETTE: &str = "recette";
pub const VERBE: &str = "verbe";

/// Qui dépend du sujet, et à quel titre.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Dependant {
    /// `recette`, `fournisseur`, `memoire`, `sollicitation`…
    pub genre: String,
    /// Le code (ou l'identifiant lisible) de ce qui dépend.
    pub code: String,
    /// **À quel titre** il dépend — la phrase qui évite de rouvrir la base pour
    /// comprendre pourquoi une ligne est là.
    pub comment: String,
}

/// Ce que le parcours a trouvé.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Impact {
    pub genre: String,
    pub sujet: String,
    /// Vrai si le sujet existe. Analyser l'impact d'un code inexistant est
    /// probablement une faute de frappe, et le dire vaut mieux que rendre zéro.
    pub existe: bool,
    pub dependants: Vec<Dependant>,
}

impl Impact {
    /// Combien d'autres déclarations en dépendent.
    pub fn total(&self) -> usize {
        self.dependants.len()
    }

    /// Rien ne dépend de ce sujet : le retirer ne casse rien.
    pub fn retirable(&self) -> bool {
        self.dependants.is_empty()
    }
}

async fn ajouter(
    db: &Db,
    dependants: &mut Vec<Dependant>,
    sql: &str,
    lien: &str,
    genre: &str,
    comment: impl Fn(&str) -> String,
) -> AppResult<()> {
    let codes: Vec<String> = sqlx::query_scalar(sql).bind(lien).fetch_all(db).await?;
    for code in codes {
        let phrase = comment(&code);
        dependants.push(Dependant {
            genre: genre.to_string(),
            code,
            comment: phrase,
        });
    }
    Ok(())
}

/// **L'analyse.** Ce qui dépend de ce sujet, et à quel titre.
pub async fn analyser(db: &Db, genre: &str, sujet: &str) -> AppResult<Impact> {
    let sujet = sujet.trim().to_string();
    let mut dependants = Vec::new();

    let existe = match genre {
        CONCEPT => crate::concept::existe(db, &sujet).await?,
        RECETTE => crate::recette::obtenir(db, &sujet).await?.is_some(),
        VERBE => crate::verbe::obtenir(&sujet).is_some(),
        autre => {
            return Err(anyhow::anyhow!(
                "genre d'analyse inconnu : « {autre} ». Attendu : {CONCEPT}, {RECETTE} ou {VERBE}."
            )
            .into())
        }
    };

    match genre {
        CONCEPT => {
            ajouter(
                db,
                &mut dependants,
                "SELECT DISTINCT r.code FROM recette_ingredient i \
                 JOIN recette r ON r.id = i.recette_id AND r.actif = 1 \
                 WHERE i.concept = ? ORDER BY r.code",
                &sujet,
                RECETTE,
                |c| format!("« {c} » l'exige comme ingrédient"),
            )
            .await?;
            ajouter(
                db,
                &mut dependants,
                "SELECT code FROM recette WHERE produit = ? AND actif = 1 ORDER BY code",
                &sujet,
                RECETTE,
                |c| format!("« {c} » le produit"),
            )
            .await?;
            ajouter(
                db,
                &mut dependants,
                "SELECT genre || COALESCE(' → ' || NULLIF(cible, ''), '') FROM fournisseur \
                 WHERE concept = ? AND actif = 1 ORDER BY genre, cible",
                &sujet,
                "fournisseur",
                |c| format!("une voie « {c} » sait le livrer"),
            )
            .await?;
            ajouter(
                db,
                &mut dependants,
                "SELECT p.nom FROM memoire m JOIN projet p ON p.id = m.projet_id \
                 WHERE m.concept = ? ORDER BY p.nom",
                &sujet,
                "memoire",
                |c| format!("« {c} » a une valeur rangée sous ce concept — elle deviendrait illisible"),
            )
            .await?;
            ajouter(
                db,
                &mut dependants,
                "SELECT p.nom FROM sollicitation s JOIN projet p ON p.id = s.projet_id \
                 WHERE s.concept = ? AND s.statut = 'ouverte' ORDER BY p.nom",
                &sujet,
                "sollicitation",
                |c| format!("une question ouverte chez « {c} » l'attend"),
            )
            .await?;
        }
        RECETTE => {
            ajouter(
                db,
                &mut dependants,
                "SELECT concept FROM fournisseur \
                 WHERE genre = 'recette' AND cible = ? AND actif = 1 ORDER BY concept",
                &sujet,
                "fournisseur",
                |c| format!("elle est déclarée comme voie pour livrer « {c} »"),
            )
            .await?;
            // Deuxième étage : les recettes qui exigent ce que celle-ci livre.
            ajouter(
                db,
                &mut dependants,
                "SELECT DISTINCT r.code FROM fournisseur f \
                 JOIN recette_ingredient i ON i.concept = f.concept \
                 JOIN recette r ON r.id = i.recette_id AND r.actif = 1 \
                 WHERE f.genre = 'recette' AND f.cible = ? AND f.actif = 1 ORDER BY r.code",
                &sujet,
                RECETTE,
                |c| format!("« {c} » compte sur elle pour un de ses ingrédients"),
            )
            .await?;
            ajouter(
                db,
                &mut dependants,
                "SELECT DISTINCT p.nom FROM sollicitation s JOIN projet p ON p.id = s.projet_id \
                 WHERE s.recette = ? AND s.statut = 'ouverte' ORDER BY p.nom",
                &sujet,
                "sollicitation",
                |c| format!("une question ouverte chez « {c} » a été posée pour elle"),
            )
            .await?;
        }
        VERBE => {
            ajouter(
                db,
                &mut dependants,
                "SELECT DISTINCT r.code FROM recette_etape e \
                 JOIN recette r ON r.id = e.recette_id AND r.actif = 1 \
                 WHERE e.verbe = ? ORDER BY r.code",
                &sujet,
                RECETTE,
                |c| format!("« {c} » l'enchaîne dans une étape"),
            )
            .await?;
        }
        _ => unreachable!("genre déjà validé"),
    }

    Ok(Impact {
        genre: genre.to_string(),
        sujet,
        existe,
        dependants,
    })
}
