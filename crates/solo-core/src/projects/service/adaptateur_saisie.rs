//! **Adaptateur d'entrée « saisie directe »** — tâche d'idéation
//! `archi-source-saisie`, premier des trois spécimens du Socle.
//!
//! « Permettre d'écrire un texte dans Solo pour qu'il devienne un élément de
//! connaissance. Spécimen le moins cher possible, et pourtant le plus
//! révélateur : il n'a aucun nom de fichier, donc il éprouve exactement la
//! béquille qu'on a décidé de retirer. »
//!
//! ## Ce que ce spécimen éprouve
//!
//! Une saisie n'a **rien** de ce dont l'ingestion se servait autrefois : pas de
//! chemin, donc pas de type dérivé ; pas de nom de fichier, donc pas de clé ;
//! pas d'emplacement, donc pas de repère. Ce qui entre est un texte, et le peu
//! que la personne a bien voulu déclarer.
//!
//! Si le contrat écrit en S11 avait la moindre hypothèse de fichier cachée, elle
//! se voit ici. C'est le but du spécimen — il n'est pas là pour être utile, il
//! est là pour casser quelque chose.
//!
//! ## L'adaptateur est une fonction pure
//!
//! [`lot`] ne touche ni la base, ni le disque, ni l'horloge : un texte entre, un
//! [`Lot`] sort. C'est la forme que le contrat commun rend possible, et c'est
//! aussi ce qui la rend testable sans base — un adaptateur qui aurait besoin
//! d'un magasin pour se décider aurait déjà trop de pouvoir.

use serde_json::{json, Value};

use crate::db::Db;
use crate::error::AppResult;
use crate::provenance::Provenance;

use super::entree::{admettre, Entrant, Lot};

/// Type attribué à une saisie qui n'en déclare pas. Une saisie **doit** avoir un
/// type — sans quoi le rendu n'aurait rien à quoi se raccrocher — mais l'exiger
/// de la personne qui écrit trois lignes serait lui demander de connaître le
/// vocabulaire avant d'avoir le droit de parler.
pub const TYPE_PAR_DEFAUT: &str = "note";

/// Ce qu'une personne fournit en écrivant directement dans Solo.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Saisie {
    /// Le texte, seul champ obligatoire.
    pub texte: String,
    /// Type déclaré, sinon [`TYPE_PAR_DEFAUT`].
    #[serde(default)]
    pub type_code: Option<String>,
    /// Titre facultatif — rangé dans les props, comme le ferait un front-matter.
    #[serde(default)]
    pub titre: Option<String>,
    /// Désignation lisible facultative. Quand elle est là, la saisie devient
    /// **citable** : un bloc `relations` écrit dans un fichier peut la viser.
    #[serde(default)]
    pub code: Option<String>,
}

/// Traduit une saisie en lot d'entrée. Fonction pure : aucune base, aucun disque.
///
/// La valeur produite a **exactement** la forme d'un élément venu d'un fichier
/// (`{ props, corps }`). Ce n'est pas une coquetterie : c'est ce qui évite au
/// rendu, aux relations et à la régénération d'avoir un cas « saisie ». Une
/// source qui entre par le contrat commun mais produit une forme à elle
/// n'aurait déplacé le problème que d'un cran.
pub fn lot(saisie: &Saisie) -> AppResult<Lot> {
    let texte = saisie.texte.trim();
    if texte.is_empty() {
        // Le contrat demande une désignation *facultative* et un contenu. Sans
        // contenu, il n'y a rien à faire entrer — et une ligne vide en base est
        // exactement le genre de bruit que le thème Identité vient de chasser.
        return Err(anyhow::anyhow!("une saisie vide n'a rien à faire entrer").into());
    }

    let props = match saisie.titre.as_deref().map(str::trim) {
        Some(t) if !t.is_empty() => json!({ "titre": t }),
        _ => Value::Null,
    };
    let type_code = match saisie.type_code.as_deref().map(str::trim) {
        Some(t) if !t.is_empty() => t,
        _ => TYPE_PAR_DEFAUT,
    };
    let cle = saisie
        .code
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(str::to_string);

    Ok(
        // Provenance « saisie » : source déclarée, **repère absent**. C'est le
        // cas normal, pas une donnée manquante (cf. `archi-id-provenance`).
        Lot::nouveau(Provenance::saisie(), "texte")
            .avec_charge(texte)
            .avec_elements(vec![
                Entrant::nouveau(type_code, json!({ "props": props, "corps": texte }))
                    .avec_cle(cle),
            ]),
    )
}

/// Fait entrer une saisie. Renvoie l'`id` de l'élément créé ou mis à jour.
pub async fn saisir(db: &Db, projet_id: i64, saisie: &Saisie) -> AppResult<i64> {
    let lot = lot(saisie)?;
    let admission = admettre(db, projet_id, &lot).await?;
    admission
        .racines
        .first()
        .copied()
        .ok_or_else(|| anyhow::anyhow!("la saisie n'est pas entrée").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_saisie_n_a_ni_chemin_ni_repere() {
        let lot = lot(&Saisie {
            texte: "reprendre le contrat d'entrée".into(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(lot.provenance.source, crate::provenance::SAISIE);
        assert_eq!(lot.provenance.repere, None);
        assert_eq!(lot.elements[0].type_code, TYPE_PAR_DEFAUT);
        assert_eq!(lot.elements[0].cle, None);
    }

    #[test]
    fn le_texte_est_deteoure_et_le_vide_refuse() {
        assert!(lot(&Saisie {
            texte: "   \n  ".into(),
            ..Default::default()
        })
        .is_err());

        let lot = lot(&Saisie {
            texte: "  un texte  ".into(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(lot.elements[0].valeur["corps"], "un texte");
    }

    #[test]
    fn les_champs_vides_valent_absents() {
        // Un formulaire renvoie des chaînes vides, pas des `None`. Les traiter
        // comme des valeurs poserait un type « » et une désignation « ».
        let lot = lot(&Saisie {
            texte: "x".into(),
            type_code: Some("  ".into()),
            titre: Some("".into()),
            code: Some(" ".into()),
        })
        .unwrap();
        assert_eq!(lot.elements[0].type_code, TYPE_PAR_DEFAUT);
        assert_eq!(lot.elements[0].cle, None);
        assert_eq!(lot.elements[0].valeur["props"], Value::Null);
    }
}
