//! Un motif qui contredit l'organisation — tâche `intra-pattern-organisation`.
//!
//! « Détecter les motifs d'usage qui contredisent l'organisation en place : un
//! module qu'on ouvre systématiquement en premier alors qu'il est en dernier,
//! une page jamais consultée, un composant qu'on replie toujours. […] Un motif
//! détecté ne modifie **rien**. Il autorise une proposition, et c'est tout son
//! rôle. »
//!
//! ## Constater n'est pas décider
//!
//! > « Confondre le constat et la décision est la façon la plus rapide de
//! > transformer une bonne rétroaction en système qui déplace les meubles la
//! > nuit. »
//!
//! Ce module **n'écrit rien**. Un test structurel le vérifie — ni `INSERT`, ni
//! `UPDATE`, ni appel à `organiser`. Ce qu'il rend est une liste de constats,
//! chacun avec la proposition qu'il **autorise** ; c'est `proposition` (tâche
//! suivante) qui la portera à la personne, par le canal des demandes.
//!
//! ## Les seuils sont déclarés
//!
//! > « Les seuils qui définissent un motif sont des constantes déclarées, jamais
//! > dérivées des mesures qu'elles filtrent — un seuil calculé sur son propre
//! > échantillon finit par se croire lui-même. »
//!
//! C'est S34 et S39, une quatrième fois.
//!
//! ## Trois motifs, et un quatrième que l'idéation nomme sans qu'on sache
//! encore le compter
//!
//! « Un sujet cherché par la carte plutôt que trouvé sur son écran » demande de
//! savoir *par où* un sujet a été ouvert, ce que les trois compteurs ne disent
//! pas. Il n'est pas détecté ici, et ce n'est pas caché : l'ajouter demande un
//! compteur de plus, pas une heuristique de moins.

use serde::Serialize;

use crate::contexte_global::{self, ModuleOrganise};
use crate::contexte_local;
use crate::db::Db;
use crate::error::AppResult;
use crate::usage::{self, Usage, OBSERVATIONS_MIN};

/// Un module « en tête » doit être ouvert au moins ce nombre de fois **de plus**
/// que le module de tête actuel — par rapport, pas par différence, pour que le
/// motif signifie la même chose sur un projet ouvert dix fois et sur un projet
/// ouvert mille fois.
pub const MODULE_EN_TETE_RAPPORT: f64 = 2.0;

/// Au-delà de cette part d'abandons, un composant est « toujours replié ».
pub const REPLIE_PART: f64 = 0.8;

/// Ce qu'un motif constate. Vocabulaire **fermé** : chaque genre suppose une
/// détection écrite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Genre {
    /// Un module ouvert bien plus que celui qui est en tête.
    ModuleEnTete,
    /// Une page jamais ouverte alors que son module l'est.
    PageJamaisConsultee,
    /// Un composant abandonné presque toujours.
    ComposantToujoursReplie,
}

/// À quelle échelle la proposition qui en découle aurait un sens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Portee {
    /// Ce projet seulement — le contexte local.
    Projet,
    /// Tout le groupe — le contexte global.
    Groupe,
}

/// Un motif détecté : un constat, et la proposition qu'il **autorise**.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Motif {
    pub genre: Genre,
    /// Ce qui est concerné : un code de module, `module/page`, ou un sujet.
    pub cible: String,
    /// À quelle échelle la proposition aurait un sens.
    pub portee: Portee,
    /// Le constat, en toutes lettres et avec ses nombres.
    pub constat: String,
    /// Ce que le motif autorise à proposer. **Pas** ce qu'il fait.
    pub autorise: String,
}

/// **Détection pure.** Reçoit l'organisation et les compteurs, rend les motifs.
///
/// Aucune base : ce qui décide de ce qu'est un motif doit pouvoir être lu et
/// testé sur une table de valeurs, exactement comme le tri du budget (S40).
pub fn detecter(
    organisation: &[ModuleOrganise],
    modules: &[Usage],
    pages: &[Usage],
    composants: &[Usage],
    portee: Portee,
) -> Vec<Motif> {
    let mut motifs = Vec::new();
    let ouverts = |liste: &[Usage], cible: &str| -> i64 {
        liste
            .iter()
            .find(|u| u.cible == cible)
            .map(|u| u.ouvert)
            .unwrap_or(0)
    };

    // ── Un module en tête ──────────────────────────────────────────────────
    if let Some(tete) = organisation.first() {
        let ouvertures_tete = ouverts(modules, &tete.code);
        for m in organisation.iter().skip(1) {
            let n = ouverts(modules, &m.code);
            if n < OBSERVATIONS_MIN {
                continue;
            }
            let rapport = if ouvertures_tete == 0 {
                f64::INFINITY
            } else {
                n as f64 / ouvertures_tete as f64
            };
            if rapport >= MODULE_EN_TETE_RAPPORT {
                motifs.push(Motif {
                    genre: Genre::ModuleEnTete,
                    cible: m.code.clone(),
                    portee,
                    constat: format!(
                        "« {} » ouvert {n} fois, « {} » qui est en tête {ouvertures_tete} fois",
                        m.code, tete.code
                    ),
                    autorise: format!("placer « {} » en tête de la navigation", m.code),
                });
            }
        }
    }

    // ── Une page jamais consultée ──────────────────────────────────────────
    for p in pages {
        if p.ouvert > 0 {
            continue;
        }
        let Some((module_code, _)) = p.cible.split_once('/') else {
            continue;
        };
        let ouvertures_module = ouverts(modules, module_code);
        if ouvertures_module >= OBSERVATIONS_MIN {
            motifs.push(Motif {
                genre: Genre::PageJamaisConsultee,
                cible: p.cible.clone(),
                portee,
                constat: format!(
                    "« {} » jamais ouverte alors que « {module_code} » l'a été {ouvertures_module} fois",
                    p.cible
                ),
                autorise: format!("retirer la page « {} », ou la fusionner", p.cible),
            });
        }
    }

    // ── Un composant toujours replié ───────────────────────────────────────
    for c in composants {
        if c.ouvert < OBSERVATIONS_MIN {
            continue;
        }
        let part = c.abandonne as f64 / c.ouvert as f64;
        if part >= REPLIE_PART {
            motifs.push(Motif {
                genre: Genre::ComposantToujoursReplie,
                cible: c.cible.clone(),
                portee,
                constat: format!(
                    "« {} » abandonné {} fois sur {} ({:.0} %)",
                    c.cible,
                    c.abandonne,
                    c.ouvert,
                    part * 100.0
                ),
                autorise: format!("descendre « {} » d'un cran, ou le déplacer", c.cible),
            });
        }
    }

    motifs
}

/// Les motifs d'un projet, sur ses propres compteurs.
pub async fn du_projet(db: &Db, projet_id: i64) -> AppResult<Vec<Motif>> {
    let organisation = contexte_global::du_projet(db, projet_id).await?;
    let modules = usage::lister(db, usage::MODULE, Some(projet_id)).await?;
    let mut pages = usage::lister(db, usage::PAGE, Some(projet_id)).await?;
    let composants = usage::lister(db, usage::COMPOSANT, Some(projet_id)).await?;

    // Les pages jamais ouvertes n'ont **aucun compteur** — c'est justement ce
    // qui les définit. On les fait apparaître à zéro depuis les déclarations.
    for m in &organisation {
        for p in contexte_local::pages(db, projet_id, &m.code).await? {
            let cible = format!("{}/{}", m.code, p.code);
            if !pages.iter().any(|u| u.cible == cible) {
                pages.push(Usage {
                    id: 0,
                    uid: String::new(),
                    niveau: usage::PAGE.into(),
                    cible,
                    projet_id: Some(projet_id),
                    ouvert: 0,
                    retenu: 0,
                    abandonne: 0,
                    premier_le: String::new(),
                    dernier_le: String::new(),
                });
            }
        }
    }

    Ok(detecter(&organisation, &modules, &pages, &composants, Portee::Projet))
}

/// Les motifs d'un groupe, sur les compteurs globaux.
pub async fn du_groupe(db: &Db, groupe_code: &str) -> AppResult<Vec<Motif>> {
    let organisation = contexte_global::organisation(db, groupe_code).await?;
    let modules = usage::lister(db, usage::MODULE, None).await?;
    let pages = usage::lister(db, usage::PAGE, None).await?;
    let composants = usage::lister(db, usage::COMPOSANT, None).await?;
    Ok(detecter(&organisation, &modules, &pages, &composants, Portee::Groupe))
}
