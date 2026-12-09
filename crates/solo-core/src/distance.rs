//! Les degrés de séparation, et l'arête vers le brut — tâches
//! `intra-distance-bornee` et `intra-arete-vers-le-brut`.
//!
//! « Mesurer, pour chaque donnée d'un projet, le nombre de gestes qui séparent
//! n'importe quelle interface de cette donnée, et **refuser à l'écriture** une
//! organisation qui dépasse la borne. »
//!
//! ## Ce qui distingue une bonne organisation d'une mauvaise
//!
//! Pas l'existence du chemin — **sa longueur** :
//!
//! > « Une promesse d'accès sans borne est vraie de presque toute interface, y
//! > compris des pires : ce qui distingue une bonne organisation n'est pas
//! > l'existence du chemin mais sa longueur. »
//!
//! ## Pourquoi le refus tombe à la déclaration
//!
//! > « Une donnée enterrée ne se signale pas : elle se découvre le jour où on la
//! > cherche, sous pression, quand le coût de la réorganisation est maximal. »
//!
//! C'est la discipline déjà appliquée quatre fois — concept inconnu (S15), cycle
//! de composition (S25), format de réponse (S52), quota d'assets (S54).
//!
//! ## Comment un geste se compte
//!
//! | geste | quand |
//! |---|---|
//! | ouvrir un module | toujours, sauf le module de tête |
//! | ouvrir une page | toujours, sauf la page de tête |
//! | descendre d'un étage dans une vue composée | par étage |
//! | ouvrir une mention ou un appel à l'action | une fois |
//! | suivre une arête vers le brut | une fois |
//!
//! Les deux premiers sont bornés par la forme (`intra-trois-niveaux`). Les trois
//! autres sont ce que cette borne surveille réellement.

use serde::Serialize;
use std::collections::BTreeMap;

use crate::db::Db;
use crate::error::AppResult;

/// **Le nombre maximum de gestes** entre l'ouverture d'un projet et n'importe
/// quelle donnée qu'il contient.
///
/// Trois, et pas quatre : c'est exactement ce que la forme du squelette permet
/// d'atteindre sans rien enterrer — un module, une page, et une ouverture. Un
/// quatrième geste voudrait dire qu'une chose n'est plus à portée de main mais à
/// portée de recherche, et l'idéation refuse ce glissement.
///
/// Déclaré, jamais dérivé d'une mesure d'usage : c'est la discipline de S34.
pub const DEGRES_MAX: usize = 3;

/// Le coût, en gestes, d'ouvrir un module puis une page.
///
/// Deux, sauf pour le module et la page de tête, qui sont déjà à l'écran quand
/// le projet s'ouvre. On compte le cas général : borner sur le meilleur cas
/// reviendrait à ne rien borner.
pub const GESTES_SQUELETTE: usize = 2;

/// Ce qu'on a mesuré pour un sujet.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mesure {
    pub sujet_code: String,
    /// Le nombre de gestes, au plus court.
    pub degres: usize,
    /// Comment on y arrive — la suite de gestes, pour que le chiffre soit
    /// discutable et pas seulement constatable.
    pub chemin: Vec<String>,
    /// Vrai si le sujet n'est atteignable qu'en suivant une arête vers le brut.
    pub par_le_brut: bool,
}

impl Mesure {
    pub fn tient(&self) -> bool {
        self.degres <= DEGRES_MAX
    }
}

/// La profondeur maximale de composition d'un sujet, en étages.
///
/// Zéro pour un sujet dont toutes les vues sont des feuilles. Bornée par
/// `PROFONDEUR_MAX` à la résolution, mais mesurée ici sur les **déclarations** —
/// c'est ce qui permet de refuser avant qu'un écran ne soit rendu.
pub async fn profondeur_declaree(db: &Db, sujet_code: &str) -> AppResult<usize> {
    profondeur_bornee(db, sujet_code, &mut Vec::new()).await
}

fn profondeur_bornee<'a>(
    db: &'a Db,
    sujet_code: &'a str,
    vus: &'a mut Vec<String>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = AppResult<usize>> + Send + 'a>> {
    Box::pin(async move {
        // Un cycle est refusé à l'écriture (S61), mais une base écrite hors de
        // l'API pourrait en contenir : la garde est là pour ne pas boucler.
        if vus.iter().any(|v| v == sujet_code) || vus.len() > crate::fournisseur::PROFONDEUR_MAX + 2
        {
            return Ok(0);
        }
        vus.push(sujet_code.to_string());

        let enfants: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT m.sujet_code FROM vue_membre m \
             JOIN vue v ON v.uid = m.vue_uid \
             WHERE v.sujet_code = ? AND v.actif = 1",
        )
        .bind(sujet_code.trim())
        .fetch_all(db)
        .await?;

        let mut max = 0;
        for enfant in enfants {
            let sous = profondeur_bornee(db, &enfant, vus).await?;
            max = max.max(sous + 1);
        }
        vus.pop();
        Ok(max)
    })
}

/// **Exige qu'un sujet reste à portée** avant de le placer dans une page.
///
/// Appelée par `contexte_local::poser_composant`. Le refus tombe donc au moment
/// où quelqu'un range, pas au moment où quelqu'un cherche.
pub async fn exiger_a_portee(db: &Db, sujet_code: &str) -> AppResult<()> {
    let profondeur = profondeur_declaree(db, sujet_code).await?;
    let degres = GESTES_SQUELETTE + profondeur;

    if degres > DEGRES_MAX {
        return Err(anyhow::anyhow!(
            "« {sujet_code} » serait à {degres} gestes de l'ouverture du projet \
             (maximum {DEGRES_MAX}) : {GESTES_SQUELETTE} pour le module et la page, \
             {profondeur} pour descendre dans les vues composées. Une donnée enterrée \
             ne se signale pas — elle se découvre le jour où on la cherche, sous \
             pression. Aplatissez la composition, ou placez le sujet enfoui \
             directement dans une page"
        )
        .into());
    }
    Ok(())
}

/// Les distances de tous les sujets placés dans un projet.
///
/// C'est ce que la carte du projet (`intra-carte-du-projet`) affiche : le seul
/// endroit où la borne devient visible pour la personne plutôt que pour le
/// développeur.
pub async fn mesurer(db: &Db, projet_id: i64) -> AppResult<Vec<Mesure>> {
    let places: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT DISTINCT c.module_code, c.page_code, c.sujet_code \
         FROM page_composant c \
         WHERE c.actif = 1 AND (c.projet_id IS NULL OR c.projet_id = ?) \
         ORDER BY c.module_code, c.page_code, c.sujet_code",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;

    // Le plus court chemin par sujet : un sujet placé deux fois compte à sa
    // meilleure place.
    let mut au_plus_court: BTreeMap<String, Mesure> = BTreeMap::new();

    for (module, page, sujet) in places {
        let profondeur = profondeur_declaree(db, &sujet).await?;
        let mesure = Mesure {
            sujet_code: sujet.clone(),
            degres: GESTES_SQUELETTE + profondeur,
            chemin: chemin(&module, &page, profondeur),
            par_le_brut: false,
        };
        au_plus_court
            .entry(sujet)
            .and_modify(|existante| {
                if mesure.degres < existante.degres {
                    *existante = mesure.clone();
                }
            })
            .or_insert(mesure);
    }

    // Les sujets qu'on n'atteint qu'en suivant une arête vers le brut : un geste
    // de plus, et il faut le compter (`intra-arete-vers-le-brut` le demande
    // explicitement — « elle doit exister, être déclarée, et **compter dans le
    // calcul de la distance** »).
    for (synthese, brut) in aretes_vers_le_brut(db, projet_id).await? {
        let depuis = au_plus_court.get(&synthese).map(|m| (m.degres, m.chemin.clone()));
        let Some((degres, mut chemin)) = depuis else {
            continue;
        };
        if au_plus_court.contains_key(&brut) {
            continue;
        }
        chemin.push(format!("ouvrir la forme brute « {brut} »"));
        au_plus_court.insert(
            brut.clone(),
            Mesure {
                sujet_code: brut,
                degres: degres + 1,
                chemin,
                par_le_brut: true,
            },
        );
    }

    Ok(au_plus_court.into_values().collect())
}

fn chemin(module: &str, page: &str, profondeur: usize) -> Vec<String> {
    let mut gestes = vec![
        format!("ouvrir le module « {module} »"),
        format!("ouvrir la page « {page} »"),
    ];
    for etage in 1..=profondeur {
        gestes.push(format!("descendre d'un étage ({etage})"));
    }
    gestes
}

/// Les couples (sujet de la synthèse, sujet de sa forme brute).
async fn aretes_vers_le_brut(db: &Db, projet_id: i64) -> AppResult<Vec<(String, String)>> {
    let lignes: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.sujet_code, b.sujet_code FROM vue s \
         JOIN vue b ON b.cible = s.cible_brut \
         WHERE s.synthese = 1 AND s.actif = 1 AND b.actif = 1 \
           AND (s.projet_id IS NULL OR s.projet_id = ?)",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Les sujets qui dépassent la borne, s'il en reste.
///
/// Ne devrait jamais rien rendre : le refus tombe à l'écriture. La fonction
/// existe pour le **constater** — une base écrite hors de l'API, ou une borne
/// resserrée après coup, laisseraient des dépassements que personne ne verrait.
pub async fn hors_portee(db: &Db, projet_id: i64) -> AppResult<Vec<Mesure>> {
    Ok(mesurer(db, projet_id)
        .await?
        .into_iter()
        .filter(|m| !m.tient())
        .collect())
}
