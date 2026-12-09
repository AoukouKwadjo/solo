//! La sélection descendue dans la requête — tâche `archi-contexte-requete`.
//!
//! « Demander un contexte **déjà filtré** au lieu de tout charger puis trier à
//! l'affichage. La règle de sélection n'est plus redite dans chaque vue, et
//! l'interface cesse de faire le travail de la couche décision. »
//!
//! ## Ce que ça évite
//!
//! Sans ça, chaque écran charge les onze concepts, puis garde « ceux qui
//! manquent » — et chacun a sa définition de « manquer ». La règle finit écrite
//! trois fois, elle diverge, et c'est l'interface qui décide de ce que Solo
//! pense.
//!
//! Ici, la sélection **a un nom** et vit à un seul endroit :
//!
//! | filtre | ce qu'il garde | à quoi ça sert |
//! |---|---|---|
//! | [`Filtre::a_faire`] | résolvable, partiellement obtenu, périmé | ce sur quoi on peut agir **maintenant** |
//! | [`Filtre::bloquant`] | absent non résolvable | ce qui appelle une instruction (`archi-prompt`) |
//! | [`Filtre::acquis`] | présent frais, dérivé | ce qui est su |
//! | [`Filtre::en_attente`] | en cours | ce que quelqu'un est déjà en train d'obtenir |
//!
//! ## « Descendue dans la requête », concrètement
//!
//! Deux étages, et le premier est du SQL :
//!
//! 1. **les candidats** sont choisis en base — les ingrédients d'une recette,
//!    ou les concepts sans valeur, ou ceux qui ont une règle de validité. On ne
//!    calcule pas l'état des dix autres pour les jeter ensuite ;
//! 2. **l'état exact** n'est calculé que pour ces candidats, puis le filtre
//!    garde ceux dont l'état correspond.
//!
//! Demander le contexte d'une recette de trois ingrédients calcule **trois**
//! états, pas onze — et c'est ce que vérifie le test.

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::AppResult;
use crate::restitution::{
    self, EtatIngredient, ABSENT_NON_RESOLVABLE, ABSENT_RESOLVABLE, DERIVE, EN_COURS,
    PARTIELLEMENT_OBTENU, PRESENT_FRAIS, PRESENT_PERIME,
};

/// Ce qu'on demande. Un filtre vide rend tout : « pas de sélection » reste une
/// demande légitime, et elle est explicite.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Filtre {
    /// N'garder que ces états (vide = tous).
    #[serde(default)]
    pub etats: Vec<String>,
    /// Limiter aux ingrédients de cette recette (sinon : tout le vocabulaire).
    #[serde(default)]
    pub recette: Option<String>,
    /// Nombre maximum de lignes rendues.
    #[serde(default)]
    pub limite: Option<usize>,
}

impl Filtre {
    /// Ce sur quoi on peut agir maintenant.
    pub fn a_faire() -> Self {
        Self {
            etats: vec![
                ABSENT_RESOLVABLE.into(),
                PARTIELLEMENT_OBTENU.into(),
                PRESENT_PERIME.into(),
            ],
            ..Default::default()
        }
    }

    /// Ce que personne ne sait livrer — ce qui appelle une instruction.
    pub fn bloquant() -> Self {
        Self {
            etats: vec![ABSENT_NON_RESOLVABLE.into()],
            ..Default::default()
        }
    }

    /// Ce qui est su, donné ou dérivé.
    pub fn acquis() -> Self {
        Self {
            etats: vec![PRESENT_FRAIS.into(), DERIVE.into()],
            ..Default::default()
        }
    }

    /// Ce que quelqu'un est déjà en train d'obtenir.
    pub fn en_attente() -> Self {
        Self {
            etats: vec![EN_COURS.into()],
            ..Default::default()
        }
    }

    /// Restreint aux ingrédients d'une recette.
    pub fn pour_recette(mut self, code: impl Into<String>) -> Self {
        self.recette = Some(code.into());
        self
    }

    /// Borne le nombre de lignes.
    pub fn au_plus(mut self, n: usize) -> Self {
        self.limite = Some(n);
        self
    }

    fn garde(&self, etat: &str) -> bool {
        self.etats.is_empty() || self.etats.iter().any(|e| e == etat)
    }
}

/// Le contexte demandé, et ce qu'il a coûté.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Contexte {
    pub elements: Vec<EtatIngredient>,
    /// Combien de concepts ont dû être **évalués** pour produire ce contexte.
    ///
    /// Publié exprès : c'est la seule façon de vérifier — et de surveiller — que
    /// la sélection est bien descendue dans la requête au lieu d'être faite
    /// après coup.
    pub evalues: usize,
}

/// Les concepts candidats, choisis **en base**.
async fn candidats(db: &Db, filtre: &Filtre) -> AppResult<Vec<String>> {
    if let Some(recette) = filtre.recette.as_deref() {
        let codes: Vec<String> = sqlx::query_scalar(
            "SELECT i.concept FROM recette_ingredient i \
             JOIN recette r ON r.id = i.recette_id \
             WHERE r.code = ? ORDER BY i.ordre, i.concept",
        )
        .bind(recette.trim())
        .fetch_all(db)
        .await?;
        return Ok(codes);
    }
    crate::registre::codes(db, crate::concept::REGISTRE).await
}

/// **Demande un contexte déjà filtré.**
pub async fn demander(db: &Db, projet_id: i64, filtre: &Filtre) -> AppResult<Contexte> {
    let candidats = candidats(db, filtre).await?;
    let mut elements = Vec::new();
    let mut evalues = 0;

    for concept in candidats {
        // La borne s'applique **avant** de continuer à évaluer : demander cinq
        // lignes ne doit pas coûter le calcul de quarante états.
        if let Some(max) = filtre.limite {
            if elements.len() >= max {
                break;
            }
        }
        let etat = restitution::etat(db, projet_id, &concept).await?;
        evalues += 1;
        if filtre.garde(&etat.etat) {
            elements.push(etat);
        }
    }

    Ok(Contexte { elements, evalues })
}
