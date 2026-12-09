//! Le socle de présentation — tâche `intra-socle-presentation`.
//!
//! « Embarquer dans le binaire un socle qui déclare les modules, les pages et
//! les vues par défaut, appliqué au premier démarrage et **idempotent**. »
//!
//! ## Le défaut qu'il évite, et qui s'est déjà produit
//!
//! > « Sans socle, la première ouverture donnerait une interface parfaitement
//! > correcte et **désespérément vide** — ce qui s'est déjà produit une fois dans
//! > ce dépôt, à l'écran Décision, et a coûté une session entière pour être
//! > réparé. »
//!
//! C'est S23 qui avait payé cette leçon pour la couche décision. Elle est
//! rejouée ici sans avoir à la réapprendre.
//!
//! ## Ce que le socle décrit, et ce qu'il ne décrit pas
//!
//! Ce que **tout projet de développement** a en commun : quatre modules, sept
//! pages, neuf sujets, douze vues. Aucun projet particulier — c'est le rôle du
//! contexte local, qui surcharge sans remplacer.
//!
//! ## Le groupe du socle
//!
//! Un projet sans groupe n'a pas d'organisation propre. Plutôt que d'inventer
//! une seconde voie, le socle déclare un **groupe** ([`GROUPE`]) et
//! `contexte_global::du_projet` s'y rabat quand un projet n'en a pas.
//!
//! Ce n'est pas un cas particulier caché : c'est la cascade déjà connue, avec un
//! étage de plus. Un projet rattaché à un vrai groupe ne voit jamais celui-ci.
//!
//! ## L'ordre du fichier porte les dépendances
//!
//! Les vues brutes sont déclarées avant les synthèses qui les citent, parce
//! qu'une synthèse déclarée avant sa source serait **refusée**
//! (`intra-arete-vers-le-brut`). L'ordre du fichier n'est donc pas une
//! convention de lecture : c'est la dépendance, rendue visible.

use include_dir::{include_dir, Dir};
use serde::{Deserialize, Serialize};

use crate::contexte_global::{self, NouveauModule};
use crate::contexte_local::{self, NouvellePage};
use crate::db::Db;
use crate::error::AppResult;
use crate::groupe::{self, NouveauGroupe};
use crate::registre::{self, NouvelleEntree};
use crate::sujet::{self, NouveauSujet};
use crate::vue::{self, NouvelleVue};

static SOCLE: Dir = include_dir!("$CARGO_MANIFEST_DIR/socle");

/// Le groupe auquel se rabat un projet qui n'en a pas.
pub const GROUPE: &str = "socle";

#[derive(Debug, Deserialize)]
struct GenreSujet {
    code: String,
    libelle: String,
}

#[derive(Debug, Deserialize)]
struct ModuleSocle {
    code: String,
    titre: String,
    #[serde(default)]
    icone: String,
    probleme: String,
    #[serde(default)]
    ordre: i64,
}

#[derive(Debug, Deserialize)]
struct ComposantSocle {
    module_code: String,
    page_code: String,
    sujet_code: String,
    #[serde(default)]
    ordre: i64,
}

#[derive(Debug, Default, Deserialize)]
struct Declarations {
    #[serde(default)]
    genres_sujet: Vec<GenreSujet>,
    #[serde(default)]
    modules: Vec<ModuleSocle>,
    #[serde(default)]
    sujets: Vec<NouveauSujet>,
    #[serde(default)]
    vues: Vec<NouvelleVue>,
    #[serde(default)]
    pages: Vec<NouvellePage>,
    #[serde(default)]
    composants: Vec<ComposantSocle>,
}

/// Ce que l'amorçage a posé.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Applique {
    pub genres: u32,
    pub modules: u32,
    pub sujets: u32,
    pub vues: u32,
    pub pages: u32,
    pub composants: u32,
}

/// Applique le socle. **Idempotent** : rejouable sans rien dupliquer ni écraser
/// une surcharge de projet.
///
/// Tout est déclaré au socle (`projet_id = NULL`). Une déclaration de projet
/// posée par ailleurs continue donc de masquer celle-ci, exactement comme une
/// voie de projet masque celle du socle depuis S23.
pub async fn amorcer(db: &Db) -> AppResult<Applique> {
    let fichier = SOCLE
        .get_file("presentation.json")
        .ok_or_else(|| anyhow::Error::msg("socle de présentation absent du binaire"))?;
    let brut = fichier
        .contents_utf8()
        .ok_or_else(|| anyhow::Error::msg("socle de présentation illisible"))?;
    let declarations: Declarations = serde_json::from_str(brut)
        .map_err(|e| anyhow::anyhow!("socle de présentation invalide : {e}"))?;

    let mut pose = Applique::default();

    for genre in &declarations.genres_sujet {
        registre::definir(
            db,
            &NouvelleEntree {
                registre: sujet::REGISTRE_GENRE.into(),
                code: genre.code.clone(),
                libelle: Some(genre.libelle.clone()),
                description: None,
                ordre: 0,
            },
        )
        .await?;
        pose.genres += 1;
    }

    groupe::declarer(
        db,
        &NouveauGroupe {
            code: GROUPE.into(),
            nom: "Socle".into(),
            ressemblance: "tout projet de développement, avant qu'un groupe ne soit \
                           déclaré pour lui"
                .into(),
            ordre: 0,
        },
    )
    .await?;

    for module in &declarations.modules {
        contexte_global::admettre(
            db,
            &NouveauModule {
                code: module.code.clone(),
                titre: module.titre.clone(),
                icone: module.icone.clone(),
                probleme: module.probleme.clone(),
            },
        )
        .await?;
        contexte_global::organiser(db, GROUPE, &module.code, module.ordre, "").await?;
        pose.modules += 1;
    }

    for s in &declarations.sujets {
        sujet::declarer(db, s).await?;
        pose.sujets += 1;
    }

    // L'ordre du fichier compte : une synthèse citée avant sa source serait
    // refusée. C'est voulu — la dépendance est portée par l'ordre, pas supposée.
    for v in &declarations.vues {
        vue::declarer(db, v).await?;
        pose.vues += 1;
    }

    for page in &declarations.pages {
        contexte_local::declarer_page(db, page).await?;
        pose.pages += 1;
    }

    for c in &declarations.composants {
        contexte_local::poser_composant(
            db,
            &c.module_code,
            &c.page_code,
            &c.sujet_code,
            c.ordre,
            None,
        )
        .await?;
        pose.composants += 1;
    }

    Ok(pose)
}
