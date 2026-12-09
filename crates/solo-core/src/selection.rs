//! Le contexte de sélection — tâche `intra-selection-etanche`.
//!
//! « Un contexte de sélection **instancie les feuilles** du graphe, il ne peut
//! ni ajouter, ni retirer, ni déplacer un nœud. Affiner un résultat et changer
//! un écran sont deux gestes distincts, et les confondre revient à laisser un
//! filtre redessiner une interface. »
//!
//! ## Les trois contextes, et pourquoi celui-ci est à part
//!
//! | contexte | portée | ce qu'il décide |
//! |---|---|---|
//! | global | un groupe de projets | quels **modules** |
//! | local | un projet | quelles **pages**, quels **composants** |
//! | **sélection** | l'instant | **rien de tout ça** |
//!
//! Les deux premiers dessinent la topologie. Le troisième la traverse sans la
//! toucher : il dit *quelle branche*, *depuis quelle date*, *pour quel auteur* —
//! et ces réponses changent ce qu'une feuille affiche, jamais quelles feuilles
//! existent.
//!
//! ## L'étanchéité est double
//!
//! 1. **Dans le schéma** — aucune table de topologie ne porte de colonne de
//!    filtre (vérifié par un test sur la migration 0042). Une zone dont la
//!    présence dépendrait d'un critère est inexprimable.
//! 2. **Dans ce module** — un critère ne peut pas *nommer* un élément de
//!    topologie. `module`, `page`, `vue`, `composant`, `sujet` sont refusés à
//!    l'écriture : sélectionner sur eux serait exactement le geste interdit,
//!    déguisé en filtre.
//!
//! Le second refus est le moins évident et le plus nécessaire. Rien n'empêche
//! techniquement d'écrire `selection.poser("page", "conflits")` ; ce qui
//! l'empêche est ce module.
//!
//! ## L'inversion que ça corrige
//!
//! L'idéation précédente avait consigné le défaut sans jamais le traiter : « la
//! couche haute charge tout et filtre elle-même, à la place de la couche qui
//! aurait dû sélectionner ». La sélection descend donc **jusqu'aux feuilles**,
//! une seule fois, au lieu d'être redite dans chaque vue — et c'est la feuille
//! qui restreint ce qu'elle demande, pas l'écran qui jette ce qu'il a reçu.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::error::AppResult;

/// Les termes qu'un critère de sélection **ne peut pas** désigner.
///
/// Chacun nomme un élément de topologie. Sélectionner sur l'un d'eux reviendrait
/// à faire décider par un filtre ce que le contexte local a décidé — le geste
/// que toute la tâche interdit.
pub const TERMES_DE_TOPOLOGIE: &[&str] = &[
    "module", "page", "vue", "composant", "sujet", "onglet", "ecran", "zone",
];

/// Ce qui affine un résultat sans toucher à l'écran.
///
/// `BTreeMap` et non `HashMap` : l'ordre d'itération doit être stable, sinon
/// deux résolutions identiques produiraient deux clés de cache différentes
/// (`intra-resolution-gardee`) et le déterminisme exigé par l'idéation
/// tomberait sur un détail de structure de données.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    criteres: BTreeMap<String, String>,
}

impl Selection {
    /// Aucune sélection — l'état de départ de toute résolution.
    pub fn aucune() -> Self {
        Self::default()
    }

    /// Pose un critère. Refuse ceux qui nomment un élément de topologie.
    ///
    /// Le refus dit **pourquoi**, et où le geste voulu appartient réellement :
    /// changer les pages d'un projet est une déclaration de contexte local, pas
    /// un filtre.
    pub fn poser(&mut self, clef: &str, valeur: &str) -> AppResult<()> {
        let clef = clef.trim().to_lowercase();
        if clef.is_empty() {
            return Err(anyhow::anyhow!("un critère de sélection demande une clé").into());
        }
        if let Some(terme) = TERMES_DE_TOPOLOGIE.iter().find(|t| clef == **t) {
            return Err(anyhow::anyhow!(
                "critère « {terme} » refusé : une sélection instancie les feuilles, \
                 elle ne déplace aucun nœud. Choisir quelles pages ou quels composants \
                 apparaissent est une déclaration de contexte local, pas un filtre"
            )
            .into());
        }
        self.criteres.insert(clef, valeur.trim().to_string());
        Ok(())
    }

    /// La valeur d'un critère, s'il est posé.
    pub fn valeur(&self, clef: &str) -> Option<&str> {
        self.criteres.get(&clef.trim().to_lowercase()).map(String::as_str)
    }

    /// Aucun critère posé.
    pub fn vide(&self) -> bool {
        self.criteres.is_empty()
    }

    pub fn len(&self) -> usize {
        self.criteres.len()
    }

    pub fn is_empty(&self) -> bool {
        self.vide()
    }

    /// Les critères, dans un ordre stable.
    pub fn criteres(&self) -> impl Iterator<Item = (&str, &str)> {
        self.criteres.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Une empreinte stable, pour distinguer deux instanciations d'un **même**
    /// écran.
    ///
    /// Elle ne sert jamais à décider de la topologie : c'est précisément ce que
    /// vérifie le test `la_selection_ne_change_jamais_la_topologie`.
    pub fn empreinte(&self) -> String {
        self.criteres
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&")
    }
}
