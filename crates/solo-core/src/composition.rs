//! La garde de profondeur — tâche d'idéation `archi-escalier-garde`.
//!
//! « Borner la récursion des recettes composites et la vérifier **par parcours
//! du graphe au moment de l'écriture**. La profondeur multiplie le coût et rend
//! le diagnostic impraticable ; une chaîne trop longue signale presque toujours
//! une recette qui fait deux choses au lieu d'une. »
//!
//! ## Pourquoi à l'écriture, et pas seulement au calcul
//!
//! S24 borne déjà la composition **quand on déplie un plan** : au-delà de trois
//! étages, le plan se dit `tronque`. C'est une sécurité, pas un diagnostic — au
//! moment où quelqu'un le voit, la déclaration fautive est écrite depuis
//! longtemps, et rien ne dit **laquelle** des cinq recettes de la chaîne est de
//! trop.
//!
//! Vérifier à l'écriture inverse la charge : la déclaration qui *crée* le
//! problème est celle qui est refusée, et le message peut nommer la chaîne
//! entière. C'est le troisième des « refus à l'écriture, jamais des surprises
//! d'exécution » que l'idéation réclame.
//!
//! ## Ce qui n'est pas refusé, et pourquoi
//!
//! L'idéation cite aussi « ingrédient sans aucun fournisseur » parmi les refus.
//! Il n'est **pas** appliqué ici, pour deux raisons :
//!
//! 1. l'ordre des déclarations deviendrait contraignant — le socle devrait être
//!    écrit en ordre topologique, et ajouter une recette avant sa voie serait
//!    impossible ;
//! 2. un ingrédient sans voie est déjà traité, et **mieux** : c'est une impasse,
//!    rapportée par le plan et transformée en instruction utile (`archi-prompt`).
//!
//! Refuser aurait donc fermé une porte que la session précédente venait
//! d'ouvrir.

use std::collections::HashSet;

use crate::db::Db;
use crate::error::AppResult;

/// Profondeur maximale d'une chaîne de composition, reprise de
/// `fournisseur::PROFONDEUR_MAX` — une seule borne, pas deux qui divergent.
pub use crate::fournisseur::PROFONDEUR_MAX;

/// Quelles recettes produisent les ingrédients de celle-ci, toutes portées
/// confondues.
///
/// Toutes portées : un cycle introduit par un seul projet reste un cycle, et le
/// refuser partout coûte moins cher que de l'expliquer une fois qu'il existe.
async fn recettes_appelees(db: &Db, code: &str) -> AppResult<Vec<String>> {
    let appelees: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT f.cible FROM recette_ingredient i \
         JOIN recette r ON r.id = i.recette_id \
         JOIN fournisseur f ON f.concept = i.concept \
         WHERE r.code = ? AND f.genre = 'recette' AND f.actif = 1 \
           AND f.cible IS NOT NULL AND f.cible <> ''",
    )
    .bind(code.trim())
    .fetch_all(db)
    .await?;
    Ok(appelees)
}

/// Quelles recettes savent produire ces concepts.
///
/// Sert au cas **hypothétique** : vérifier une déclaration **avant** de l'écrire,
/// donc avec des ingrédients qui ne sont pas encore en base. Sans ça, il faudrait
/// écrire puis défaire — et défaire proprement est toujours plus difficile qu'il
/// n'y paraît.
async fn recettes_produisant(db: &Db, concepts: &[String]) -> AppResult<Vec<String>> {
    let mut sortie = Vec::new();
    for concept in concepts {
        let mut cibles: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT cible FROM fournisseur \
             WHERE concept = ? AND genre = 'recette' AND actif = 1 \
               AND cible IS NOT NULL AND cible <> ''",
        )
        .bind(concept.trim())
        .fetch_all(db)
        .await?;
        sortie.append(&mut cibles);
    }
    sortie.sort();
    sortie.dedup();
    Ok(sortie)
}

/// Le chemin le plus long partant de cette recette, et le chemin lui-même.
///
/// Parcours **itératif** : une pile explicite plutôt qu'une récursion, parce
/// qu'une garde contre la récursion infinie qui déborde elle-même la pile serait
/// une plaisanterie.
pub async fn analyser(db: &Db, code: &str) -> AppResult<Chaine> {
    analyser_depuis(db, code, None).await
}

/// Le même parcours, en supposant que la racine exige ces ingrédients-là.
///
/// `None` = lire les ingrédients en base (recette existante). `Some` = ceux
/// d'une déclaration **en cours**, pas encore écrite.
pub async fn analyser_depuis(
    db: &Db,
    code: &str,
    ingredients_racine: Option<&[String]>,
) -> AppResult<Chaine> {
    let racine = code.trim().to_string();
    // (recette, chemin depuis la racine)
    let mut pile: Vec<(String, Vec<String>)> = vec![(racine.clone(), vec![racine.clone()])];
    let mut profondeur = 0usize;
    let mut plus_long = vec![racine.clone()];
    let mut vues: HashSet<String> = HashSet::new();

    while let Some((courante, chemin)) = pile.pop() {
        if chemin.len() - 1 > profondeur {
            profondeur = chemin.len() - 1;
            plus_long = chemin.clone();
        }
        // Garde de sûreté du parcours lui-même : au-delà du double de la borne,
        // on a déjà tout ce qu'il faut pour refuser, inutile de continuer.
        if chemin.len() > PROFONDEUR_MAX * 2 + 2 {
            continue;
        }
        let appelees = match (&ingredients_racine, chemin.len()) {
            // Racine d'une déclaration en cours : ses ingrédients ne sont pas
            // encore en base, l'appelant nous les donne.
            (Some(ingredients), 1) => recettes_produisant(db, ingredients).await?,
            _ => recettes_appelees(db, &courante).await?,
        };
        for suivante in appelees {
            if chemin.contains(&suivante) {
                let mut cycle = chemin.clone();
                cycle.push(suivante);
                return Ok(Chaine {
                    profondeur,
                    plus_long: cycle.clone(),
                    cycle: Some(cycle),
                });
            }
            if !vues.insert(format!("{courante}→{suivante}")) {
                continue; // arête déjà explorée
            }
            let mut suite = chemin.clone();
            suite.push(suivante.clone());
            pile.push((suivante, suite));
        }
    }

    Ok(Chaine {
        profondeur,
        plus_long,
        cycle: None,
    })
}

/// Ce qu'un parcours a trouvé.
#[derive(Debug, Clone, PartialEq)]
pub struct Chaine {
    /// Nombre d'étages sous la racine (0 = la recette ne compose rien).
    pub profondeur: usize,
    /// La plus longue chaîne trouvée, racine comprise.
    pub plus_long: Vec<String>,
    /// Le cycle, s'il y en a un — la chaîne qui revient sur ses pas.
    pub cycle: Option<Vec<String>>,
}

impl Chaine {
    /// Rend la chaîne lisible : `a → b → c`.
    fn trace(chemin: &[String]) -> String {
        chemin.join(" → ")
    }
}

/// **Le refus.** Vérifie qu'une recette ne crée ni cycle ni chaîne trop longue.
///
/// Le message nomme la chaîne entière : sans elle, « profondeur dépassée » est
/// une information qu'il faut aller chercher soi-même, ce qui revient à ne pas
/// l'avoir donnée.
pub async fn exiger_bornee(db: &Db, code: &str) -> AppResult<()> {
    exiger_bornee_depuis(db, code, None).await
}

/// Le refus, appliqué à une déclaration **en cours d'écriture**.
pub async fn exiger_bornee_depuis(
    db: &Db,
    code: &str,
    ingredients_racine: Option<&[String]>,
) -> AppResult<()> {
    let chaine = analyser_depuis(db, code, ingredients_racine).await?;

    if let Some(cycle) = &chaine.cycle {
        return Err(anyhow::anyhow!(
            "cycle de composition : {}. Une recette ne peut pas dépendre, même \
             indirectement, de ce qu'elle produit — sinon rien ne peut commencer.",
            Chaine::trace(cycle)
        )
        .into());
    }
    if chaine.profondeur > PROFONDEUR_MAX {
        return Err(anyhow::anyhow!(
            "chaîne de composition trop longue ({} étages, maximum {PROFONDEUR_MAX}) : {}. \
             La profondeur multiplie le coût et rend le diagnostic impraticable ; une \
             chaîne trop longue signale presque toujours une recette qui fait deux choses \
             au lieu d'une.",
            chaine.profondeur,
            Chaine::trace(&chaine.plus_long)
        )
        .into());
    }
    Ok(())
}

/// Vérifie **toutes** les recettes actives — ce que la garde ne peut pas voir
/// depuis une seule déclaration.
///
/// Déclarer une voie au milieu d'un graphe peut allonger une chaîne à laquelle
/// on ne pensait pas ; c'est la seule façon de s'en apercevoir sans attendre
/// qu'un plan se dise tronqué.
pub async fn exiger_toutes_bornees(db: &Db) -> AppResult<()> {
    let codes: Vec<String> =
        sqlx::query_scalar("SELECT code FROM recette WHERE actif = 1 ORDER BY code")
            .fetch_all(db)
            .await?;
    for code in codes {
        exiger_bornee(db, &code).await?;
    }
    Ok(())
}
