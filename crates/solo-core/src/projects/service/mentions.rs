//! Les **mentions** : `[[code]]`, écrit n'importe où dans un texte de
//! connaissance, devient un lien vers l'élément qu'il nomme.
//!
//! La syntaxe ne crée rien de neuf : `code` est la désignation que l'élément a
//! reçue à son entrée (table `alias`, S9), le nom d'une idéation
//! (front-matter `ideation:`), ou le code d'une note. Ce module dit ce que
//! chaque code désigne ; **où** l'afficher est l'affaire de l'interface, qui
//! connaît ses écrans.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;
use sqlx::Row;

use crate::db::Db;
use crate::error::AppResult;

/// Ce qu'un code désigne.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Cible {
    pub code: String,
    /// `note` · `ideation` · `element`.
    pub genre: &'static str,
    /// Le type de l'élément (pour une idéation : `ideation`).
    pub type_code: String,
    /// Le type de la **racine** de l'élément — le fichier d'où il vient. C'est
    /// lui qui décide de l'écran.
    pub racine_type: String,
    /// L'idéation de la racine, s'il y en a une : l'écran s'y place.
    pub ideation: Option<String>,
    /// Un libellé lisible (`titre`, `nom`, `label`), sinon rien.
    pub titre: Option<String>,
}

fn libelle(valeur: &str) -> Option<String> {
    let v: Value = serde_json::from_str(valeur).ok()?;
    let props = v.get("props")?;
    ["titre", "nom", "label", "title"]
        .iter()
        .find_map(|k| props.get(*k).and_then(|x| x.as_str()))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn ideation_de(valeur: &str) -> Option<String> {
    let v: Value = serde_json::from_str(valeur).ok()?;
    v.get("props")?.get("ideation")?.as_str().map(str::to_string)
}

/// Toutes les cibles du projet, triées par code. Un même code ne désigne qu'une
/// cible : une note passe devant une idéation, qui passe devant un élément.
pub async fn cibles(db: &Db, projet_id: i64) -> AppResult<Vec<Cible>> {
    // Chaque élément et sa racine, en une requête : l'arbre est remonté par SQL
    // plutôt qu'en N allers-retours.
    let lignes = sqlx::query(
        "WITH RECURSIVE montee(depart, id, parent_id) AS ( \
             SELECT id, id, parent_id FROM element_connaissance WHERE projet_id = ? \
             UNION ALL \
             SELECT m.depart, p.id, p.parent_id FROM element_connaissance p JOIN montee m ON p.id = m.parent_id \
         ) \
         SELECT e.uid, e.cle, e.valeur, e.parent_id, t.code AS type_code, \
                rt.code AS racine_type, r.valeur AS racine_valeur \
         FROM montee m \
         JOIN element_connaissance e ON e.id = m.depart \
         JOIN element_connaissance r ON r.id = m.id \
         JOIN type_connaissance t ON t.id = e.type_id \
         JOIN type_connaissance rt ON rt.id = r.type_id \
         WHERE m.parent_id IS NULL",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;

    struct Info {
        cle: Option<String>,
        valeur: String,
        racine: bool,
        type_code: String,
        racine_type: String,
        racine_valeur: String,
    }
    let mut par_uid: HashMap<String, Info> = HashMap::new();
    for l in &lignes {
        let parent: Option<i64> = l.try_get("parent_id")?;
        par_uid.insert(
            l.try_get("uid")?,
            Info {
                cle: l.try_get("cle")?,
                valeur: l.try_get("valeur")?,
                racine: parent.is_none(),
                type_code: l.try_get("type_code")?,
                racine_type: l.try_get("racine_type")?,
                racine_valeur: l.try_get("racine_valeur")?,
            },
        );
    }

    let mut sortie: HashMap<String, (u8, Cible)> = HashMap::new();
    let mut poser = |rang: u8, c: Cible| {
        match sortie.get(&c.code) {
            Some((r, _)) if *r <= rang => {}
            _ => {
                sortie.insert(c.code.clone(), (rang, c));
            }
        }
    };

    for info in par_uid.values() {
        // Les notes, par leur code.
        if info.racine && info.type_code == super::notes::TYPE_NOTE {
            if let Some(cle) = &info.cle {
                poser(
                    0,
                    Cible {
                        code: cle.clone(),
                        genre: "note",
                        type_code: info.type_code.clone(),
                        racine_type: info.racine_type.clone(),
                        ideation: None,
                        titre: libelle(&info.valeur),
                    },
                );
            }
        }
        // Les idéations, par leur nom.
        if info.racine && info.type_code.starts_with("idee") {
            if let Some(nom) = ideation_de(&info.valeur) {
                poser(
                    1,
                    Cible {
                        code: nom.clone(),
                        genre: "ideation",
                        type_code: "ideation".into(),
                        racine_type: info.type_code.clone(),
                        ideation: Some(nom),
                        titre: None,
                    },
                );
            }
        }
    }

    // Les éléments, par leur désignation (S9).
    for a in crate::alias::lister(db, projet_id).await? {
        let Some(info) = par_uid.get(&a.element_uid) else { continue };
        poser(
            2,
            Cible {
                code: a.code.clone(),
                genre: "element",
                type_code: info.type_code.clone(),
                racine_type: info.racine_type.clone(),
                ideation: ideation_de(&info.racine_valeur),
                titre: libelle(&info.valeur),
            },
        );
    }

    let mut v: Vec<Cible> = sortie.into_values().map(|(_, c)| c).collect();
    v.sort_by(|a, b| a.code.cmp(&b.code));
    Ok(v)
}

/// Les codes mentionnés dans un texte, dans l'ordre, sans doublon. Le libellé
/// facultatif (`[[code|libellé]]`) est ignoré : c'est le code qui désigne.
pub fn extraire(texte: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut reste = texte;
    while let Some(debut) = reste.find("[[") {
        let apres = &reste[debut + 2..];
        let Some(fin) = apres.find("]]") else { break };
        let dedans = &apres[..fin];
        let code = dedans.split('|').next().unwrap_or("").trim();
        if !code.is_empty() && !code.contains('\n') && !out.iter().any(|c| c == code) {
            out.push(code.to_string());
        }
        reste = &apres[fin + 2..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::model::NouveauProjet;

    #[test]
    fn extraire_les_mentions() {
        assert_eq!(
            extraire("voir [[solo-ux]] et [[hh-12|le paiement]], puis [[solo-ux]] ; [[ ]] [[ouvert"),
            vec!["solo-ux".to_string(), "hh-12".to_string()]
        );
    }

    #[tokio::test]
    async fn une_note_une_ideation_et_un_element_se_resolvent() {
        let db = crate::db::connect_test().await;
        let p = crate::projects::service::creer_projet(
            &db,
            &NouveauProjet { nom: "M".into(), chemin: "C:/m".into(), type_projet: None, description: None },
        )
        .await
        .unwrap()
        .id;
        super::super::notes::enregistrer(&db, p, None, "Compte rendu", "voir [[mm-paiement]]")
            .await
            .unwrap();
        crate::projects::service::ingerer_element(
            &db,
            p,
            "idee-mindmap",
            Some("general"),
            &serde_json::json!({ "props": { "ideation": "mm", "titre": "Mind map" }, "corps": "" }),
            &crate::provenance::Provenance::saisie(),
        )
        .await
        .unwrap();

        let c = cibles(&db, p).await.unwrap();
        let par = |code: &str| c.iter().find(|x| x.code == code).cloned();
        assert_eq!(par("compte-rendu").unwrap().genre, "note");
        let idee = par("mm").expect("l'idéation est citable par son nom");
        assert_eq!((idee.genre, idee.racine_type.as_str()), ("ideation", "idee-mindmap"));
        let el = par("general").expect("un élément est citable par sa désignation");
        assert_eq!(el.genre, "element");
        assert_eq!(el.ideation.as_deref(), Some("mm"));
        assert_eq!(el.titre.as_deref(), Some("Mind map"));
    }
}
