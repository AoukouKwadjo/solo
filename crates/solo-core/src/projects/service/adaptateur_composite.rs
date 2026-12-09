//! **Adaptateur d'entrée « lot composite »** — tâche d'idéation
//! `archi-entree-composite`, troisième et dernier spécimen du Socle.
//!
//! « Faire entrer d'un seul coup un ensemble dont les membres se référencent —
//! pages, feuilles de style, ressources — avec une racine désignée. Les liens
//! internes se résolvent comme des alias, dans l'espace de noms du lot. Le lot
//! compte pour **une entrée**, jamais pour N fichiers. »
//!
//! ## L'hypothèse que ce spécimen casse
//!
//! Les deux premiers spécimens apportaient des éléments **isolés** : une saisie
//! ne parle de rien, une ligne de tableur ne parle pas des autres lignes. Un lot
//! cohésif, si — et il connaît ses liens au moment où il entre.
//!
//! Avant lui, un lien ne pouvait naître que d'un bloc `relations` écrit dans un
//! fichier, résolu après coup par une passe séparée. Le contrat a donc gagné un
//! second amendement : **une entrée peut apporter des liens** entre ce qu'elle
//! apporte (`Lot.liens`).
//!
//! ## L'espace de noms, sans notion de portée
//!
//! Deux sites peuvent tous deux avoir une page `index` et une feuille `style`.
//! Si leurs membres entraient sous ces noms-là, le second écraserait le premier
//! — ou, depuis S13, se ferait refuser sa désignation.
//!
//! La solution tient en une ligne : **l'adaptateur préfixe**. Un membre
//! s'appelle `<lot>/<membre>`, et l'isolement en découle sans que la porte, la
//! table d'alias ni le magasin n'aient à connaître une notion de portée. C'est
//! le même principe que depuis S6 — le repère appartient à la source, le cœur
//! ne l'interprète pas.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::db::Db;
use crate::error::AppResult;
use crate::provenance::Provenance;

use super::entree::{admettre, Entrant, Lien, Lot};

/// Type de la racine quand le lot n'en déclare pas.
pub const TYPE_RACINE: &str = "lot";
/// Type d'un membre quand il n'en déclare pas.
pub const TYPE_MEMBRE: &str = "membre";
/// Relation posée entre un membre et ce qu'il référence.
const RELATION: &str = "depend_de";

/// Un membre du lot : un nom **local**, un contenu, et ce qu'il référence.
#[derive(Debug, Clone, Deserialize)]
pub struct Membre {
    /// Nom local, unique dans le lot (`index`, `style.css`, `logo`…).
    pub nom: String,
    #[serde(default)]
    pub type_code: Option<String>,
    #[serde(default)]
    pub contenu: String,
    #[serde(default)]
    pub props: Option<Value>,
    /// Noms **locaux** d'autres membres. Une référence qui ne vise personne
    /// laisse une trace au lieu de disparaître.
    #[serde(default)]
    pub references: Vec<String>,
}

/// Un ensemble cohésif entrant en une fois, avec une racine désignée.
#[derive(Debug, Clone, Deserialize)]
pub struct Composite {
    /// Désignation de la racine — c'est elle qui nomme l'espace de noms.
    pub nom: String,
    #[serde(default)]
    pub type_code: Option<String>,
    #[serde(default)]
    pub description: String,
    pub membres: Vec<Membre>,
}

/// Ce qu'un lot a produit.
#[derive(Debug, Clone, serde::Serialize)]
pub struct EntreeComposite {
    /// Racine + membres.
    pub elements: u32,
    /// Liens internes créés.
    pub liens: u32,
}

/// Désignation complète d'un membre : le lot le préfixe, et c'est tout
/// l'espace de noms.
fn designation(lot: &str, membre: &str) -> String {
    format!("{}/{}", lot.trim(), membre.trim())
}

/// Traduit un lot composite en lot d'entrée. Fonction **pure** : ni base, ni
/// disque — la même forme que les deux autres adaptateurs.
pub fn lot(composite: &Composite) -> AppResult<Lot> {
    let nom = composite.nom.trim();
    if nom.is_empty() {
        // Sans racine désignée, les membres n'auraient pas d'espace de noms — et
        // deux lots se marcheraient dessus au premier nom commun.
        return Err(anyhow::anyhow!("un lot composite doit avoir une racine désignée").into());
    }
    if composite.membres.iter().any(|m| m.nom.trim().is_empty()) {
        return Err(anyhow::anyhow!("un membre de lot doit avoir un nom").into());
    }

    let mut liens = Vec::new();
    let membres: Vec<Entrant> = composite
        .membres
        .iter()
        .map(|m| {
            let cle = designation(nom, &m.nom);
            for cible in &m.references {
                liens.push(Lien {
                    de: cle.clone(),
                    type_lien: RELATION.into(),
                    // Une référence est **locale** : elle est préfixée comme le
                    // reste, donc elle ne peut pas viser un autre lot par accident.
                    vers: designation(nom, cible),
                });
            }
            Entrant::nouveau(
                m.type_code.clone().unwrap_or_else(|| TYPE_MEMBRE.into()),
                json!({
                    "props": m.props.clone().unwrap_or(Value::Null),
                    "corps": m.contenu,
                }),
            )
            .avec_cle(Some(cle))
        })
        .collect();

    // Les membres sont les **enfants** de la racine : le lot reste un objet, pas
    // une poignée d'éléments qui se trouvaient là en même temps.
    let racine = Entrant::nouveau(
        composite
            .type_code
            .clone()
            .unwrap_or_else(|| TYPE_RACINE.into()),
        json!({ "props": json!({ "membres": composite.membres.len() }), "corps": composite.description }),
    )
    .avec_cle(Some(nom.to_string()))
    .avec_enfants(membres);

    Ok(Lot::nouveau(Provenance::depuis("composite", None), "lot")
        .avec_charge(serde_json::to_string(&noms(composite)).unwrap_or_default())
        .avec_elements(vec![racine])
        .avec_liens(liens))
}

/// Trace d'audit : ce que le lot contenait, sans son contenu (qui peut peser).
fn noms(composite: &Composite) -> Vec<String> {
    composite.membres.iter().map(|m| m.nom.clone()).collect()
}

/// Fait entrer un lot composite.
pub async fn ingerer_composite(
    db: &Db,
    projet_id: i64,
    composite: &Composite,
) -> AppResult<EntreeComposite> {
    let lot = lot(composite)?;
    let admission = admettre(db, projet_id, &lot).await?;
    Ok(EntreeComposite {
        elements: admission.elements,
        liens: admission.liens,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site() -> Composite {
        Composite {
            nom: "site-vitrine".into(),
            type_code: None,
            description: "trois pages et une feuille de style".into(),
            membres: vec![
                Membre {
                    nom: "index".into(),
                    type_code: Some("page".into()),
                    contenu: "accueil".into(),
                    props: None,
                    references: vec!["style".into(), "contact".into()],
                },
                Membre {
                    nom: "contact".into(),
                    type_code: Some("page".into()),
                    contenu: "formulaire".into(),
                    props: None,
                    references: vec!["style".into()],
                },
                Membre {
                    nom: "style".into(),
                    type_code: Some("feuille".into()),
                    contenu: "body{}".into(),
                    props: None,
                    references: vec![],
                },
            ],
        }
    }

    #[test]
    fn les_membres_sont_les_enfants_de_la_racine() {
        let lot = lot(&site()).unwrap();
        assert_eq!(lot.elements.len(), 1, "une seule racine");
        assert_eq!(lot.elements[0].cle.as_deref(), Some("site-vitrine"));
        assert_eq!(lot.elements[0].enfants.len(), 3);
    }

    #[test]
    fn les_noms_de_membres_sont_prefixes_par_le_lot() {
        let lot = lot(&site()).unwrap();
        let cles: Vec<&str> = lot.elements[0]
            .enfants
            .iter()
            .filter_map(|e| e.cle.as_deref())
            .collect();
        assert_eq!(
            cles,
            vec!["site-vitrine/index", "site-vitrine/contact", "site-vitrine/style"]
        );
    }

    #[test]
    fn les_references_locales_deviennent_des_liens_prefixes() {
        let lot = lot(&site()).unwrap();
        assert_eq!(lot.liens.len(), 3);
        assert_eq!(lot.liens[0].de, "site-vitrine/index");
        assert_eq!(lot.liens[0].vers, "site-vitrine/style");
        assert!(lot.liens.iter().all(|l| l.type_lien == RELATION));
    }

    #[test]
    fn un_lot_sans_racine_ou_un_membre_sans_nom_est_refuse() {
        let mut sans_racine = site();
        sans_racine.nom = "  ".into();
        assert!(lot(&sans_racine).is_err());

        let mut membre_anonyme = site();
        membre_anonyme.membres[1].nom = "".into();
        assert!(lot(&membre_anonyme).is_err());
    }
}
