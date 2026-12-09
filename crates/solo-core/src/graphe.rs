//! Le graphe ET/OU de présentation — tâche `intra-graphe-et-ou`.
//!
//! « Résoudre un écran comme un **sous-arbre solution** d'un graphe ET/OU, et
//! non comme un chemin. »
//!
//! ## Pourquoi un sous-arbre et pas un chemin
//!
//! Un chemin choisit une suite de nœuds. Or montrer un sujet composé demande
//! **tous** ses morceaux, et chacun rouvre un choix. La solution n'est donc pas
//! une ligne mais un arbre : à chaque nœud OU on retient une branche, à chaque
//! nœud ET on les garde toutes.
//!
//! ## La bipartition ne se vérifie pas, elle est inexprimable
//!
//! | nœud | ce que c'est | ce qu'il fait de ses enfants |
//! |---|---|---|
//! | **OU** | un sujet | en retient **un** — le meilleur au moment donné |
//! | **ET** | une vue | les garde **tous** — il lui faut ses morceaux |
//!
//! Les arêtes vivent dans `vue_membre`, qui va toujours d'une vue vers un sujet.
//! Un sujet ne peut pas pointer vers un sujet : ce n'est pas une règle vérifiée,
//! c'est la forme de la table. Il n'y a donc rien à tester sur ce point, et
//! c'est le meilleur état possible d'une contrainte.
//!
//! ## Le calcul
//!
//! De bas en haut, sans heuristique et sans retour arrière — donc en temps
//! linéaire et **déterministe**. C'est ce dernier point qui compte le plus :
//! l'idéation exige que le même contexte donne le même écran, toujours.
//!
//! - à un nœud **ET**, le coût est la somme des enfants **par dimension**, plus
//!   le coût propre du nœud ;
//! - à un nœud **OU**, c'est le meilleur enfant selon l'ordre du moment.
//!
//! La précision qui rend le calcul possible vient de `intra-ordre-partage` :
//! l'interdiction d'additionner porte sur les deux **dimensions entre elles**,
//! jamais sur deux valeurs d'une même dimension. On somme donc **dans** une
//! dimension, jamais **entre** les dimensions.
//!
//! ## Trois bornes, toutes héritées
//!
//! Aucune n'est inventée ici :
//!
//! - **profondeur** — `fournisseur::PROFONDEUR_MAX` (3), de `archi-escalier-garde` ;
//! - **résolutions** — `fournisseur::RESOLUTIONS_MAX` (12), de `archi-borne-resolution` ;
//! - **cycle** — refusé à l'écriture, comme la composition de recettes (S25).
//!
//! Une seconde borne divergerait de la première exactement comme une seconde
//! règle d'ordre.

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::AppResult;
use crate::fournisseur::{PROFONDEUR_MAX, RESOLUTIONS_MAX};
use crate::densite::Cran;
use crate::selection::Selection;
use crate::vue::{self, Ecart, Moment, Vue};

/// Deux coûts, jamais additionnés entre eux.
///
/// Le type existe pour rendre cette règle **impossible à enfreindre par
/// distraction** : il n'offre que `plus`, qui additionne dimension par
/// dimension, et aucune méthode ne rend un total.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Couts {
    pub rendu: i64,
    pub attention: i64,
}

impl Couts {
    /// Somme **dans** chaque dimension. Jamais **entre** elles.
    pub fn plus(self, autre: Couts) -> Couts {
        Couts {
            rendu: self.rendu + autre.rendu,
            attention: self.attention + autre.attention,
        }
    }

    /// Le couple attendu par `fournisseur::ordre_couts`.
    pub fn couple(self) -> (i64, i64) {
        (self.rendu, self.attention)
    }
}

/// Un nœud du sous-arbre solution : une vue retenue, et ses morceaux résolus.
///
/// `Deserialize` parce que l'arbre se garde sérialisé (`intra-resolution-gardee`)
/// et doit se relire tel quel — c'est ce qui évite de repayer une résolution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Retenu {
    /// Le sujet montré — le nœud OU dont ce nœud est la branche retenue.
    pub sujet_code: String,
    /// La vue retenue — le nœud ET.
    pub vue: Vue,
    /// Le coût **cumulé** du sous-arbre, propre compris.
    pub couts: Couts,
    /// Les morceaux, dans l'ordre déclaré.
    pub morceaux: Vec<Retenu>,
    /// Les morceaux facultatifs qu'on n'a pas su résoudre. Jamais tus.
    pub morceaux_absents: Vec<String>,
    /// La sélection **instanciée ici**, et seulement sur une feuille.
    ///
    /// Toujours `None` à la sortie de [`resoudre`] : la résolution ne connaît
    /// pas la sélection, et c'est [`Retenu::instancier`] qui la pose ensuite.
    /// L'étanchéité de `intra-selection-etanche` devient ainsi **structurelle** —
    /// la topologie ne peut pas dépendre d'une sélection qui n'existe pas encore
    /// quand elle se calcule — et c'est ce qui rend l'arbre **gardable**
    /// (`intra-resolution-gardee`) : un seul arbre sert toutes les sélections.
    ///
    /// `None` sur un nœud composé, même après instanciation : un agencement
    /// n'interroge rien, il réunit des morceaux qui, eux, savent quoi demander.
    pub selection: Option<Selection>,
}

impl Retenu {
    /// Le nombre de nœuds du sous-arbre — ce que la borne de résolutions compte.
    pub fn taille(&self) -> usize {
        1 + self.morceaux.iter().map(Retenu::taille).sum::<usize>()
    }

    /// Les cibles du sous-arbre, dans l'ordre de rendu. C'est ce que le client
    /// consomme : une suite de noms, sans aucune décision restante.
    pub fn cibles(&self) -> Vec<&str> {
        let mut noms = vec![self.vue.cible.as_str()];
        for m in &self.morceaux {
            noms.extend(m.cibles());
        }
        noms
    }

    /// Pose une sélection sur les **feuilles** de l'arbre, et rend le résultat.
    ///
    /// Fonction **pure** : elle ne lit rien, ne touche à aucune structure, et
    /// c'est ce qui fait toute la troisième vitesse. Un changement de sélection
    /// ne repaie pas une résolution de graphe — il repasse sur un arbre déjà
    /// calculé, en mémoire.
    ///
    /// Elle ne peut pas ajouter, retirer ni déplacer un nœud : il n'y a
    /// littéralement aucune ligne pour le faire, et un test le vérifie.
    pub fn instancier(&self, selection: &Selection) -> Retenu {
        let morceaux: Vec<Retenu> =
            self.morceaux.iter().map(|m| m.instancier(selection)).collect();
        let feuille = morceaux.is_empty();
        Retenu {
            sujet_code: self.sujet_code.clone(),
            vue: self.vue.clone(),
            couts: self.couts,
            morceaux,
            morceaux_absents: self.morceaux_absents.clone(),
            selection: feuille.then(|| selection.clone()),
        }
    }
}

/// Pourquoi un sujet n'a pas pu être montré.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "raison", content = "detail")]
pub enum Irresolu {
    /// Aucune vue n'est déclarée pour ce sujet.
    AucuneVue,
    /// Des vues existent, mais toutes sont écartées. Chacune dit pourquoi.
    ToutesEcartees(Vec<Ecart>),
    /// Une vue composée manque d'un morceau **obligatoire**.
    MorceauManquant(String),
    /// La borne de profondeur est atteinte.
    TropProfond(usize),
    /// La borne de résolutions est atteinte.
    TropDeResolutions(usize),
}

/// Ce que la résolution a produit.
#[derive(Debug, Clone, Serialize)]
pub struct Resolution {
    pub sujet_code: String,
    /// Le sous-arbre, s'il en existe un.
    pub retenu: Option<Retenu>,
    /// Sinon — ou en plus, pour les morceaux perdus — pourquoi.
    pub irresolus: Vec<(String, Irresolu)>,
    /// Vrai si une borne a arrêté le calcul. Un plan tronqué **le dit** (S24).
    pub tronque: bool,
}

/// Compteur de résolutions, partagé par toute la descente.
struct Budget {
    restant: usize,
    tronque: bool,
}

/// **Résout un sujet** : rend le sous-arbre solution, ou dit pourquoi il n'y en
/// a pas.
///
/// Ne masque rien : les morceaux facultatifs absents et les sujets irrésolus
/// sont rendus avec leur raison. C'est ce qui permettra à la dégradation de
/// décider quoi montrer à la place.
pub async fn resoudre(
    db: &Db,
    projet_id: i64,
    sujet_code: &str,
    moment: Moment,
    capacites: &[String],
) -> AppResult<Resolution> {
    resoudre_au_cran(db, projet_id, sujet_code, moment, capacites, Cran::Plein).await
}

/// Résout un sujet **en n'acceptant que les vues d'un cran donné**.
///
/// C'est ce que consomme l'échelle de dégradation (`intra-degradation`) : elle
/// redemande le même sujet un cran plus bas quand le plein ne tient pas.
///
/// Le cran ne s'applique qu'à la **racine**. Les morceaux d'une vue composée
/// gardent leur propre cran déclaré : dégrader un tableau de bord ne doit pas
/// dégrader chacune de ses jauges, sinon un cran de moins en haut en ferait
/// perdre trois en bas.
pub async fn resoudre_au_cran(
    db: &Db,
    projet_id: i64,
    sujet_code: &str,
    moment: Moment,
    capacites: &[String],
    cran: Cran,
) -> AppResult<Resolution> {
    let mut budget = Budget {
        restant: RESOLUTIONS_MAX,
        tronque: false,
    };
    let mut irresolus = Vec::new();

    let retenu = descendre(
        db,
        projet_id,
        sujet_code,
        moment,
        capacites,
        Some(cran),
        0,
        &mut budget,
        &mut irresolus,
    )
    .await?;

    Ok(Resolution {
        sujet_code: sujet_code.trim().to_string(),
        retenu,
        irresolus,
        tronque: budget.tronque,
    })
}

/// La descente. Récursive, mais **bornée en profondeur avant d'être appelée** :
/// une pile qui déborde n'est pas une erreur qu'on peut rendre.
///
/// `Box::pin` parce qu'une `async fn` récursive n'a pas de taille connue.
#[allow(clippy::too_many_arguments)]
fn descendre<'a>(
    db: &'a Db,
    projet_id: i64,
    sujet_code: &'a str,
    moment: Moment,
    capacites: &'a [String],
    // `Some` seulement à la racine : les morceaux gardent leur cran déclaré.
    cran: Option<Cran>,
    etage: usize,
    budget: &'a mut Budget,
    irresolus: &'a mut Vec<(String, Irresolu)>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = AppResult<Option<Retenu>>> + Send + 'a>> {
    Box::pin(async move {
        let code = sujet_code.trim().to_string();

        if etage > PROFONDEUR_MAX {
            budget.tronque = true;
            irresolus.push((code, Irresolu::TropProfond(PROFONDEUR_MAX)));
            return Ok(None);
        }
        if budget.restant == 0 {
            budget.tronque = true;
            irresolus.push((code, Irresolu::TropDeResolutions(RESOLUTIONS_MAX)));
            return Ok(None);
        }
        budget.restant -= 1;

        // Nœud OU : les candidats, déjà classés et jugés par le moment.
        let jugees = vue::classees(db, projet_id, &code, moment, capacites).await?;
        if jugees.is_empty() {
            irresolus.push((code, Irresolu::AucuneVue));
            return Ok(None);
        }

        let retenues: Vec<&Vue> = jugees
            .iter()
            .filter(|j| j.ecart.is_none())
            .filter(|j| match cran {
                None => true,
                Some(c) => j.vue.cran == c.code(),
            })
            .map(|j| &j.vue)
            .collect();
        if retenues.is_empty() {
            let raisons = jugees.iter().filter_map(|j| j.ecart.clone()).collect();
            irresolus.push((code, Irresolu::ToutesEcartees(raisons)));
            return Ok(None);
        }

        // On essaie les candidats **dans l'ordre**. Le premier qui se résout
        // entièrement gagne : c'est ce qui rend le calcul linéaire. Passer au
        // suivant n'est pas un retour arrière — c'est un candidat éliminé parce
        // qu'il lui manque un morceau, pas parce qu'un autre était meilleur.
        let mut dernier_echec = None;
        for candidate in retenues {
            match composer(
                db, projet_id, candidate, moment, capacites, etage, budget, irresolus,

            )
            .await?
            {
                Ok(retenu) => return Ok(Some(retenu)),
                Err(manquant) => dernier_echec = Some(manquant),
            }
        }

        irresolus.push((
            code,
            Irresolu::MorceauManquant(dernier_echec.unwrap_or_default()),
        ));
        Ok(None)
    })
}

/// Nœud ET : réunit les morceaux d'une vue et somme **par dimension**.
///
/// Rend `Err(sujet)` si un morceau **obligatoire** manque — la vue est alors
/// irréalisable et l'appelant essaiera la suivante.
#[allow(clippy::too_many_arguments)]
fn composer<'a>(
    db: &'a Db,
    projet_id: i64,
    v: &'a Vue,
    moment: Moment,
    capacites: &'a [String],
    etage: usize,
    budget: &'a mut Budget,
    irresolus: &'a mut Vec<(String, Irresolu)>,
) -> std::pin::Pin<
    Box<dyn std::future::Future<Output = AppResult<Result<Retenu, String>>> + Send + 'a>,
> {
    Box::pin(async move {
        let membres = membres(db, &v.uid).await?;

        let mut couts = Couts {
            rendu: v.cout_rendu,
            attention: v.cout_attention,
        };
        let mut morceaux = Vec::new();
        let mut morceaux_absents = Vec::new();

        for (sujet_membre, obligatoire) in membres {
            match descendre(
                db,
                projet_id,
                &sujet_membre,
                moment,
                capacites,
                None,
                etage + 1,
                budget,
                irresolus,
            )
            .await?
            {
                Some(sous_arbre) => {
                    couts = couts.plus(sous_arbre.couts);
                    morceaux.push(sous_arbre);
                }
                None if obligatoire => return Ok(Err(sujet_membre)),
                None => morceaux_absents.push(sujet_membre),
            }
        }

        Ok(Ok(Retenu {
            sujet_code: v.sujet_code.clone(),
            vue: v.clone(),
            couts,
            morceaux,
            morceaux_absents,
            selection: None,
        }))
    })
}

/// Les morceaux d'une vue, dans l'ordre déclaré.
async fn membres(db: &Db, vue_uid: &str) -> AppResult<Vec<(String, bool)>> {
    let lignes: Vec<(String, i64)> = sqlx::query_as(
        "SELECT sujet_code, obligatoire FROM vue_membre WHERE vue_uid = ? \
         ORDER BY ordre, sujet_code",
    )
    .bind(vue_uid)
    .fetch_all(db)
    .await?;
    Ok(lignes.into_iter().map(|(s, o)| (s, o != 0)).collect())
}

/// Déclare qu'une vue a besoin d'un sujet — une arête du graphe.
///
/// Refuse le cycle **à l'écriture**. C'est la seule des trois gardes qui ne peut
/// pas se calculer sur une ligne isolée, donc la seule qui demande du code ;
/// c'est aussi exactement la discipline de `archi-escalier-garde` (S25), où la
/// même garde existe pour la composition de recettes.
pub async fn composer_de(
    db: &Db,
    vue_uid: &str,
    sujet_membre: &str,
    ordre: i64,
    obligatoire: bool,
) -> AppResult<()> {
    let porteur: Option<String> =
        sqlx::query_scalar("SELECT sujet_code FROM vue WHERE uid = ?")
            .bind(vue_uid)
            .fetch_optional(db)
            .await?;
    let porteur = porteur.ok_or_else(|| {
        anyhow::Error::msg(format!("vue « {vue_uid} » inconnue : déclarez-la d'abord"))
    })?;

    let membre = crate::sujet::exiger(db, sujet_membre).await?.code;

    if let Some(boucle) = chaine_vers(db, &membre, &porteur, PROFONDEUR_MAX + 2).await? {
        return Err(anyhow::anyhow!(
            "cycle refusé : « {porteur} » finirait par avoir besoin de lui-même \
             ({}). Un écran qui se contient est un écran qui ne se rend jamais",
            boucle.join(" → ")
        )
        .into());
    }

    sqlx::query(
        "INSERT INTO vue_membre (vue_uid, sujet_code, ordre, obligatoire) \
         VALUES (?, ?, ?, ?) \
         ON CONFLICT(vue_uid, sujet_code) DO UPDATE SET \
           ordre = excluded.ordre, obligatoire = excluded.obligatoire",
    )
    .bind(vue_uid)
    .bind(&membre)
    .bind(ordre)
    .bind(obligatoire as i64)
    .execute(db)
    .await?;
    Ok(())
}

/// Existe-t-il une chaîne de composition de `depart` jusqu'à `cible` ? Rend le
/// chemin trouvé, pour que le refus puisse le nommer.
///
/// Parcours en largeur, borné : un graphe déjà cyclique — écrit hors de cette
/// API — ne doit pas faire tourner la garde indéfiniment.
async fn chaine_vers(
    db: &Db,
    depart: &str,
    cible: &str,
    profondeur_max: usize,
) -> AppResult<Option<Vec<String>>> {
    let mut a_voir = vec![vec![depart.to_string()]];
    let mut vus = std::collections::HashSet::new();

    for _ in 0..profondeur_max {
        let mut suivants = Vec::new();
        for chemin in a_voir {
            let dernier = chemin.last().expect("chemin non vide").clone();
            if dernier == cible {
                return Ok(Some(chemin));
            }
            if !vus.insert(dernier.clone()) {
                continue;
            }
            let enfants: Vec<String> = sqlx::query_scalar(
                "SELECT m.sujet_code FROM vue_membre m \
                 JOIN vue v ON v.uid = m.vue_uid \
                 WHERE v.sujet_code = ?",
            )
            .bind(&dernier)
            .fetch_all(db)
            .await?;
            for enfant in enfants {
                let mut suite = chemin.clone();
                suite.push(enfant);
                suivants.push(suite);
            }
        }
        if suivants.is_empty() {
            return Ok(None);
        }
        a_voir = suivants;
    }
    Ok(None)
}

/// Retire une arête.
pub async fn decomposer(db: &Db, vue_uid: &str, sujet_membre: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM vue_membre WHERE vue_uid = ? AND sujet_code = ?")
        .bind(vue_uid)
        .bind(sujet_membre.trim())
        .execute(db)
        .await?;
    Ok(())
}
