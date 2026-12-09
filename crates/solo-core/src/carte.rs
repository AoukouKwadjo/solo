//! La carte du projet — tâche `intra-carte-du-projet`.
//!
//! « Offrir une vue qui montre **le graphe lui-même** : ce que ce projet
//! contient, où c'est rangé, à quelle distance, et ce qui a été mentionné sans
//! être montré. »
//!
//! ## Pourquoi celle-ci et pas une autre
//!
//! > « C'est la **seule vue que cette idéation prescrit nommément**. Toutes les
//! > autres sont déclarées, pas décidées ici. »
//!
//! La raison est logique et non esthétique : un graphe dont on **promet** la
//! traversabilité doit pouvoir se montrer. C'est aussi le seul endroit où la
//! borne de distance devient visible pour la personne plutôt que pour le
//! développeur, et où l'on constate d'un coup d'œil qu'une chose existe sans
//! être affichée nulle part.
//!
//! ## Ce que la carte n'est pas
//!
//! Elle n'est pas un écran de réglage. Elle **montre** — elle ne déplace rien,
//! ne déclare rien, ne retire rien. Réorganiser reste une déclaration de
//! contexte, et une proposition validée pour le global. Une carte qui
//! réorganiserait serait la sélection qui redessine l'interface
//! (`intra-selection-etanche`), en plus visible.
//!
//! ## Ce qu'elle rend
//!
//! Un graphe **plat** — des nœuds et des arêtes — plutôt qu'un arbre imbriqué.
//! Deux raisons : c'est ce qu'attend un rendu de graphe côté client, et un sujet
//! peut apparaître à plusieurs endroits, ce qu'un arbre ne sait pas dire sans
//! le dupliquer.
//!
//! Le placement, lui, n'est pas décidé ici. Le cœur rend la **structure** ; le
//! client la dispose avec un layout hiérarchique déterministe. Un placement
//! calculé par simulation donnerait deux dessins pour deux ouvertures, ce que
//! l'idéation interdit.

use serde::Serialize;
use std::collections::BTreeMap;

use crate::db::Db;
use crate::densite::Cran;
use crate::distance::{self, Mesure};
use crate::error::AppResult;
use crate::squelette::Squelette;
use crate::vue::Moment;

/// Ce qu'un nœud représente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Genre {
    Projet,
    Module,
    Page,
    Sujet,
}

/// Un nœud de la carte.
#[derive(Debug, Clone, Serialize)]
pub struct Noeud {
    /// Identifiant stable dans la carte : `module:git`, `page:git/etat`,
    /// `sujet:branches`. Stable d'une ouverture à l'autre, donc utilisable comme
    /// clé de rendu.
    pub id: String,
    pub genre: Genre,
    pub libelle: String,
    /// Le nombre de gestes depuis l'ouverture du projet. `None` pour la racine.
    pub degres: Option<usize>,
    /// Pour un sujet : à quel cran il est effectivement montré.
    pub cran: Option<Cran>,
    /// Vrai si le sujet existe mais n'apparaît sur **aucune** page.
    ///
    /// C'est la moitié de la raison d'être de la carte : « constater d'un coup
    /// d'œil qu'une chose existe sans être affichée nulle part ».
    pub orphelin: bool,
    /// Le chemin, en toutes lettres. Un chiffre est constatable, une suite de
    /// gestes est discutable.
    pub chemin: Vec<String>,
}

/// Ce qu'une arête représente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lien {
    /// Le nœud d'arrivée est rangé dans celui de départ.
    Contient,
    /// Une synthèse mène à sa forme brute (`intra-arete-vers-le-brut`).
    VersLeBrut,
}

/// Une arête de la carte.
#[derive(Debug, Clone, Serialize)]
pub struct Arete {
    pub de: String,
    pub vers: String,
    pub lien: Lien,
}

/// La carte complète.
#[derive(Debug, Clone, Serialize)]
pub struct Carte {
    pub projet_id: i64,
    pub noeuds: Vec<Noeud>,
    pub aretes: Vec<Arete>,
    /// La borne, rendue au client : c'est ici qu'elle devient visible pour la
    /// personne. Sans elle, un « 3 » sur un nœud ne veut rien dire.
    pub degres_max: usize,
    /// Les sujets déclarés qui n'apparaissent nulle part.
    pub orphelins: Vec<String>,
    /// Les sujets au-delà de la borne. Vide si tout a été écrit par l'API.
    pub hors_portee: Vec<String>,
}

/// Dresse la carte d'un projet.
///
/// Prend le squelette **déjà assemblé** plutôt que de le refaire : la carte est
/// une lecture de ce qui est montré, pas une seconde résolution. La recalculer
/// donnerait deux vérités sur le même écran.
pub async fn dresser(
    db: &Db,
    projet_id: i64,
    squelette: &Squelette,
) -> AppResult<Carte> {
    let mesures: BTreeMap<String, Mesure> = distance::mesurer(db, projet_id)
        .await?
        .into_iter()
        .map(|m| (m.sujet_code.clone(), m))
        .collect();

    let mut noeuds = vec![Noeud {
        id: format!("projet:{projet_id}"),
        genre: Genre::Projet,
        libelle: format!("Projet {projet_id}"),
        degres: Some(0),
        cran: None,
        orphelin: false,
        chemin: Vec::new(),
    }];
    let mut aretes = Vec::new();
    let mut sujets_places = Vec::new();

    for module in &squelette.modules {
        let id_module = format!("module:{}", module.code);
        noeuds.push(Noeud {
            id: id_module.clone(),
            genre: Genre::Module,
            libelle: module.titre.clone(),
            degres: Some(1),
            cran: None,
            orphelin: false,
            chemin: vec![format!("ouvrir le module « {} »", module.code)],
        });
        aretes.push(Arete {
            de: format!("projet:{projet_id}"),
            vers: id_module.clone(),
            lien: Lien::Contient,
        });

        for page in &module.pages {
            let id_page = format!("page:{}/{}", module.code, page.code);
            noeuds.push(Noeud {
                id: id_page.clone(),
                genre: Genre::Page,
                libelle: page.titre.clone(),
                degres: Some(2),
                cran: None,
                orphelin: false,
                chemin: vec![
                    format!("ouvrir le module « {} »", module.code),
                    format!("ouvrir la page « {} »", page.code),
                ],
            });
            aretes.push(Arete {
                de: id_module.clone(),
                vers: id_page.clone(),
                lien: Lien::Contient,
            });

            // Montrés **et** reste : la carte ne distingue pas par la présence
            // mais par le cran. C'est tout l'objet de l'échelle de dégradation —
            // ce qui est au plancher est là, simplement moins visible.
            for montre in page.composants.iter().chain(page.reste.iter()) {
                let id_sujet = format!("sujet:{}", montre.sujet_code);
                sujets_places.push(montre.sujet_code.clone());
                let mesure = mesures.get(&montre.sujet_code);
                noeuds.push(Noeud {
                    id: id_sujet.clone(),
                    genre: Genre::Sujet,
                    libelle: montre.libelle.clone(),
                    degres: mesure.map(|m| m.degres),
                    cran: Some(montre.cran),
                    orphelin: false,
                    chemin: mesure.map(|m| m.chemin.clone()).unwrap_or_default(),
                });
                aretes.push(Arete {
                    de: id_page.clone(),
                    vers: id_sujet,
                    lien: Lien::Contient,
                });
            }
        }
    }

    // Les arêtes vers le brut, et les sujets qu'on n'atteint que par elles.
    for (synthese, brut) in aretes_brutes(db, projet_id).await? {
        aretes.push(Arete {
            de: format!("sujet:{synthese}"),
            vers: format!("sujet:{brut}"),
            lien: Lien::VersLeBrut,
        });
        if !sujets_places.contains(&brut) {
            sujets_places.push(brut.clone());
            let mesure = mesures.get(&brut);
            noeuds.push(Noeud {
                id: format!("sujet:{brut}"),
                genre: Genre::Sujet,
                libelle: brut.clone(),
                degres: mesure.map(|m| m.degres),
                cran: None,
                orphelin: false,
                chemin: mesure.map(|m| m.chemin.clone()).unwrap_or_default(),
            });
        }
    }

    // **Ce qui existe sans être affiché nulle part.**
    let mut orphelins = Vec::new();
    for sujet in crate::sujet::lister(db, None).await? {
        if sujets_places.contains(&sujet.code) {
            continue;
        }
        orphelins.push(sujet.code.clone());
        noeuds.push(Noeud {
            id: format!("sujet:{}", sujet.code),
            genre: Genre::Sujet,
            libelle: sujet.libelle,
            degres: None,
            cran: None,
            orphelin: true,
            chemin: Vec::new(),
        });
    }

    let hors_portee = distance::hors_portee(db, projet_id)
        .await?
        .into_iter()
        .map(|m| m.sujet_code)
        .collect();

    Ok(Carte {
        projet_id,
        noeuds,
        aretes,
        degres_max: distance::DEGRES_MAX,
        orphelins,
        hors_portee,
    })
}

async fn aretes_brutes(db: &Db, projet_id: i64) -> AppResult<Vec<(String, String)>> {
    let lignes: Vec<(String, String)> = sqlx::query_as(
        "SELECT DISTINCT s.sujet_code, b.sujet_code FROM vue s \
         JOIN vue b ON b.cible = s.cible_brut \
         WHERE s.synthese = 1 AND s.actif = 1 AND b.actif = 1 \
           AND (s.projet_id IS NULL OR s.projet_id = ?) \
         ORDER BY s.sujet_code, b.sujet_code",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

impl Carte {
    /// Les nœuds d'un genre donné.
    pub fn du_genre(&self, genre: Genre) -> Vec<&Noeud> {
        self.noeuds.iter().filter(|n| n.genre == genre).collect()
    }

    /// Le nœud portant cet identifiant.
    pub fn noeud(&self, id: &str) -> Option<&Noeud> {
        self.noeuds.iter().find(|n| n.id == id)
    }
}

/// Dresse la carte en assemblant le squelette au passage — la voie courante.
pub async fn du_projet(
    db: &Db,
    projet_id: i64,
    moment: Moment,
    capacites: &[String],
) -> AppResult<Carte> {
    let squelette = crate::squelette::assembler(db, projet_id, moment, capacites).await?;
    dresser(db, projet_id, &squelette).await
}
