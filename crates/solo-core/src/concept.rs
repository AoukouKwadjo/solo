//! Le vocabulaire contrôlé — tâche d'idéation `archi-concept-vocabulaire`.
//!
//! « Exiger qu'un ingrédient référence un concept déclaré et refuser tout code
//! inconnu. Créer un concept devient un acte délibéré et visible au lieu d'un
//! effet de bord de la frappe — c'est la seule parade déterministe à la
//! duplication de sens, celle qui tue la réutilisation. »
//!
//! ## Deux vocabulaires, deux politiques opposées
//!
//! Solo a maintenant deux listes de mots, et elles ne se gouvernent pas pareil :
//!
//! | | `type_connaissance` | `concept` |
//! |---|---|---|
//! | qui l'alimente | n'importe quelle source, à l'entrée | une déclaration explicite |
//! | code inconnu | **créé** à la volée | **refusé** |
//! | pourquoi | une source doit pouvoir entrer sans permission | un ingrédient qui invente son sens rend la réutilisation impossible |
//!
//! Ce n'est pas une incohérence, c'est la même règle appliquée à deux objets
//! différents. Un type dit *de quoi a l'air* un élément ; un concept dit *ce
//! qu'on demande*. Trois noms pour la même demande, et plus personne ne retrouve
//! ce qui existe déjà — c'est le problème que l'Ishikawa
//! `archi-derive-declarative` place en tête de la duplication.
//!
//! ## Ce qu'on n'essaie pas de faire
//!
//! Détecter que « client » et « acheteur » désignent la même idée demanderait de
//! **comprendre** : l'idéation l'a explicitement abandonné (`archi-decl-semantique`).
//! Ce module n'attrape donc pas le sens — il attrape la **frappe** : `type-projet`,
//! `typeprojet` et `Type_Projet` se réduisent à la même empreinte, et le second
//! est refusé en nommant le premier. Déterministe, sans une once d'IA.
//!
//! ## Pourquoi rien n'est semé ici
//!
//! Le registre `collection` ou `module` décrit **Solo** ; un vocabulaire
//! d'ingrédients décrit les **projets**. Le semer dans une migration
//! reviendrait à décider à leur place. Le socle déclaratif embarqué est une
//! tâche à part entière (`archi-portee-cascade`), et c'est là qu'il faudra
//! trancher — pas ici, en passant.

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::AppResult;
use crate::registre::{self, EntreeRegistre, NouvelleEntree};

/// Nom du registre qui porte le vocabulaire (cf. `crate::registre`).
pub const REGISTRE: &str = "concept";

/// Ce qu'il faut fournir pour déclarer un concept.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NouveauConcept {
    pub code: String,
    #[serde(default)]
    pub libelle: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub ordre: i64,
}

/// Forme imposée aux codes : minuscules, chiffres, et `-` ou `.` en séparateur
/// **interne**.
///
/// Une forme libre laisserait entrer `Titre `, `titre_2` et `TITRE` comme trois
/// concepts distincts — la duplication qu'on cherche justement à empêcher, sous
/// sa forme la plus bête.
pub(crate) fn forme_code_valide(code: &str) -> bool {
    if code.is_empty() || code.len() > 64 {
        return false;
    }
    let octets = code.as_bytes();
    let alphanumerique = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    if !alphanumerique(octets[0]) || !alphanumerique(octets[octets.len() - 1]) {
        return false;
    }
    let mut precedent_separateur = false;
    for &c in octets {
        if alphanumerique(c) {
            precedent_separateur = false;
        } else if c == b'-' || c == b'.' {
            if precedent_separateur {
                return false; // pas de `--` ni de `-.`
            }
            precedent_separateur = true;
        } else {
            return false;
        }
    }
    true
}

/// Réduit un code à ce qu'il reste quand on enlève la façon de l'écrire.
/// `type-projet`, `TypeProjet` et `type_projet` ont la même empreinte.
fn empreinte(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Déclare un concept. **Acte délibéré** : c'est le seul moyen d'en créer un.
///
/// Redéclarer un concept existant met à jour son libellé (et le réactive) : on
/// ne fabrique pas un doublon parce que quelqu'un précise une description.
pub async fn declarer(db: &Db, nouveau: &NouveauConcept) -> AppResult<EntreeRegistre> {
    let code = nouveau.code.trim();
    if !forme_code_valide(code) {
        return Err(anyhow::anyhow!(
            "code de concept invalide : « {code} ». Attendu : minuscules, chiffres, \
             séparés par « - » ou « . » (ex. « type-projet »)."
        )
        .into());
    }

    // Quasi-doublon de frappe : même empreinte, code différent. On refuse **en
    // nommant l'existant**, sinon le refus n'aide pas à choisir.
    let empreinte_neuve = empreinte(code);
    for existant in registre::lister(db, REGISTRE).await? {
        if existant.code != code && empreinte(&existant.code) == empreinte_neuve {
            return Err(anyhow::anyhow!(
                "« {code} » ne se distingue de « {} » que par la façon de l'écrire. \
                 Utilise « {} », ou choisis un code qui ne s'y réduit pas.",
                existant.code,
                existant.code
            )
            .into());
        }
    }

    registre::definir(
        db,
        &NouvelleEntree {
            registre: REGISTRE.into(),
            code: code.into(),
            libelle: nouveau.libelle.clone(),
            description: nouveau.description.clone(),
            ordre: nouveau.ordre,
        },
    )
    .await
}

/// Le vocabulaire déclaré, dans l'ordre.
pub async fn lister(db: &Db) -> AppResult<Vec<EntreeRegistre>> {
    registre::lister(db, REGISTRE).await
}

/// Retire un concept du vocabulaire actif (désactivation, pas suppression :
/// des déclarations peuvent encore s'y référer).
pub async fn retirer(db: &Db, code: &str) -> AppResult<()> {
    registre::desactiver(db, REGISTRE, code.trim()).await
}

/// Ce concept est-il déclaré ?
pub async fn existe(db: &Db, code: &str) -> AppResult<bool> {
    Ok(registre::codes(db, REGISTRE)
        .await?
        .iter()
        .any(|c| c == code.trim()))
}

/// **Le refus.** Vérifie que tous ces codes sont déclarés, et échoue en les
/// nommant tous s'il en manque.
///
/// Tous, et pas le premier : refuser un import de douze colonnes une colonne à
/// la fois, c'est douze allers-retours pour apprendre ce qu'une seule phrase
/// pouvait dire. Le message donne aussi le geste à faire — l'erreur qui ne dit
/// pas quoi faire finit par être contournée.
pub async fn exiger(db: &Db, codes: &[&str]) -> AppResult<()> {
    if codes.is_empty() {
        return Ok(());
    }
    let declares = registre::codes(db, REGISTRE).await?;
    let mut inconnus: Vec<&str> = codes
        .iter()
        .map(|c| c.trim())
        .filter(|c| !declares.iter().any(|d| d == c))
        .collect();
    inconnus.sort_unstable();
    inconnus.dedup();

    if inconnus.is_empty() {
        return Ok(());
    }
    Err(anyhow::anyhow!(
        "concept(s) non déclaré(s) : {}. Un ingrédient ne peut pas inventer son \
         vocabulaire : déclare-le d'abord, ou vise un concept existant ({}).",
        inconnus.join(", "),
        if declares.is_empty() {
            "aucun pour l'instant".to_string()
        } else {
            declares.join(", ")
        }
    )
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_forme_des_codes_est_contrainte() {
        for bon in ["titre", "type-projet", "cout.machine", "a1", "x-2.y"] {
            assert!(forme_code_valide(bon), "« {bon} » devrait être accepté");
        }
        for mauvais in [
            "", "Titre", "type_projet", "titre ", "-titre", "titre-", "a--b", "a-.b", "é",
        ] {
            assert!(!forme_code_valide(mauvais), "« {mauvais} » devrait être refusé");
        }
    }

    #[test]
    fn l_empreinte_efface_la_facon_d_ecrire() {
        assert_eq!(empreinte("type-projet"), "typeprojet");
        assert_eq!(empreinte("Type_Projet"), "typeprojet");
        assert_eq!(empreinte("TypeProjet"), "typeprojet");
        // …mais pas le sens : deux mots différents restent différents.
        assert_ne!(empreinte("client"), empreinte("acheteur"));
    }
}
