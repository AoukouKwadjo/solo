//! Le socle déclaratif embarqué — tâche d'idéation `archi-portee-cascade`.
//!
//! « Embarquer le socle déclaratif dans le binaire et l'ingérer au premier
//! démarrage, comme les gabarits actuels. Un projet le **surcharge** depuis son
//! propre `.solo/` **sans le remplacer**, et ne peut en aucun cas y ajouter un
//! verbe. »
//!
//! ## Pourquoi un socle
//!
//! Depuis S15, un ingrédient doit référencer un concept déclaré ; depuis S16, une
//! recette énumère ce qu'elle exige ; depuis S17, une voie dit qui sait livrer
//! quoi. Tout cela fonctionne — et reste **vide** tant que personne n'a rien
//! déclaré. L'écran Décision de S20 était correct et désespérément blanc.
//!
//! Le socle est ce qui rend l'outil utile à la première ouverture : onze
//! concepts, deux recettes, dix voies. Il ne décrit pas un projet particulier ;
//! il décrit ce que **tout** projet de développement a en commun.
//!
//! ## Trois portées, trois traitements
//!
//! | | portée | pourquoi |
//! |---|---|---|
//! | concepts | globale | un vocabulaire par projet, ce sont des synonymes qui recommencent |
//! | recettes | globale | leur intérêt est d'être réutilisées ailleurs |
//! | **voies** | **globale ou projet** | comment obtenir quelque chose *ici* varie légitimement |
//!
//! Une voie de projet **prime** sur celle du socle pour le même
//! `(concept, genre)`, sans la remplacer : les autres projets gardent la leur.
//! C'est le sens exact de « surcharge sans remplacer ».
//!
//! ## Et les verbes ?
//!
//! Le format n'a pas de section pour eux, et n'en aura pas. Le vocabulaire
//! exécutable est un tableau `const` du binaire (`archi-registre-verbes`) :
//! aucun fichier, embarqué ou fourni par un projet, ne peut l'étendre. Un test
//! vérifie qu'une déclaration qui tenterait d'ajouter un verbe est refusée.

use include_dir::{include_dir, Dir};
use serde::Deserialize;

use crate::db::Db;
use crate::error::AppResult;

/// Le socle, embarqué dans le binaire comme les gabarits `.solo/`.
static SOCLE: Dir = include_dir!("$CARGO_MANIFEST_DIR/socle");

/// Ce qu'un fichier de déclarations peut contenir.
///
/// Aucune section « verbes » : ce n'est pas un oubli, c'est la frontière.
#[derive(Debug, Default, Deserialize)]
pub struct Declarations {
    #[serde(default)]
    pub concepts: Vec<crate::concept::NouveauConcept>,
    #[serde(default)]
    pub recettes: Vec<crate::recette::NouvelleRecette>,
    #[serde(default)]
    pub fournisseurs: Vec<crate::fournisseur::NouveauFournisseur>,
}

/// Ce qu'une application de déclarations a produit.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Applique {
    pub concepts: u32,
    pub recettes: u32,
    pub fournisseurs: u32,
}

/// Refus explicite d'une section interdite.
///
/// Le message compte plus que le refus : quelqu'un qui écrit `"verbes": [...]`
/// a une intention légitime — étendre ce que Solo sait faire — et doit
/// comprendre pourquoi ce n'est pas là que ça se passe.
fn refuser_les_sections_interdites(brut: &serde_json::Value) -> AppResult<()> {
    for interdite in ["verbes", "verbe", "primitives"] {
        if brut.get(interdite).is_some() {
            return Err(anyhow::anyhow!(
                "section « {interdite} » interdite dans une déclaration : le vocabulaire \
                 exécutable est fixé dans le binaire et ne s'étend que par du code relu \
                 (archi-registre-verbes). Une déclaration compose des verbes, elle n'en \
                 invente jamais."
            )
            .into());
        }
    }
    Ok(())
}

/// Lit des déclarations JSON. Les clés commençant par `_` sont des commentaires.
pub fn lire(json: &str) -> AppResult<Declarations> {
    let brut: serde_json::Value =
        serde_json::from_str(json).map_err(|e| anyhow::anyhow!("déclarations illisibles : {e}"))?;
    refuser_les_sections_interdites(&brut)?;
    let decl: Declarations = serde_json::from_value(brut)
        .map_err(|e| anyhow::anyhow!("déclarations invalides : {e}"))?;
    Ok(decl)
}

/// Applique des déclarations, éventuellement **pour un projet** (`portee`).
///
/// L'ordre est imposé par les dépendances et n'est pas négociable : les concepts
/// d'abord, sinon les recettes et les voies qui les visent seraient refusées
/// (`archi-concept-vocabulaire`). Les refus à l'écriture font donc le travail de
/// validation — il n'y en a pas d'autre ici.
pub async fn appliquer(
    db: &Db,
    decl: &Declarations,
    portee: Option<i64>,
) -> AppResult<Applique> {
    let mut applique = Applique {
        concepts: 0,
        recettes: 0,
        fournisseurs: 0,
    };

    for c in &decl.concepts {
        // Un concept déjà déclaré est simplement précisé : redéclarer n'est pas
        // dupliquer (cf. `concept::declarer`).
        crate::concept::declarer(db, c).await?;
        applique.concepts += 1;
    }
    for r in &decl.recettes {
        crate::recette::declarer(db, r).await?;
        applique.recettes += 1;
    }
    for f in &decl.fournisseurs {
        crate::fournisseur::declarer_pour(db, f, portee).await?;
        applique.fournisseurs += 1;
    }
    Ok(applique)
}

/// Ingère le socle embarqué. **Idempotent** : à appeler à chaque démarrage sans
/// se demander si c'est le premier.
pub async fn amorcer(db: &Db) -> AppResult<Applique> {
    let fichier = SOCLE
        .get_file("socle.json")
        .ok_or_else(|| anyhow::anyhow!("socle embarqué introuvable"))?;
    let json = fichier
        .contents_utf8()
        .ok_or_else(|| anyhow::anyhow!("socle embarqué illisible"))?;
    let decl = lire(json)?;
    appliquer(db, &decl, None).await
}

/// Charge les déclarations propres à un projet, depuis `.solo/decision.json`.
///
/// Absent = rien à faire, et ce n'est pas une erreur : la plupart des projets se
/// contentent du socle. Les voies déclarées ici ne valent **que** pour ce
/// projet.
// DETTE: comme l'ingestion des fichiers `.solo/`, ceci lit le disque depuis le
// cœur. À passer derrière le contrat de magasin (`archi-magasin-contrat`) avant
// toute compilation pour le navigateur.
#[cfg(feature = "systeme-natif")]
pub async fn charger_projet(db: &Db, projet_id: i64) -> AppResult<Option<Applique>> {
    let chemin: String = sqlx::query_scalar("SELECT chemin FROM projet WHERE id = ?")
        .bind(projet_id)
        .fetch_one(db)
        .await?;
    let fichier = std::path::Path::new(&chemin)
        .join(".solo")
        .join("decision.json");
    if !fichier.exists() {
        return Ok(None);
    }
    let json = std::fs::read_to_string(&fichier).map_err(anyhow::Error::from)?;
    let decl = lire(&json)?;
    Ok(Some(appliquer(db, &decl, Some(projet_id)).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_socle_embarque_est_lisible_et_coherent() {
        let json = SOCLE
            .get_file("socle.json")
            .unwrap()
            .contents_utf8()
            .unwrap();
        let decl = lire(json).unwrap();

        assert!(decl.concepts.len() >= 10);
        assert!(!decl.recettes.is_empty());
        assert!(!decl.fournisseurs.is_empty());

        // Toute voie et tout ingrédient visent un concept **du socle** : sinon
        // l'amorçage échouerait au premier démarrage, ce qui est le pire moment
        // pour découvrir une faute de frappe.
        let codes: Vec<&str> = decl.concepts.iter().map(|c| c.code.as_str()).collect();
        for f in &decl.fournisseurs {
            assert!(codes.contains(&f.concept.as_str()), "voie orpheline : {}", f.concept);
        }
        for r in &decl.recettes {
            assert!(codes.contains(&r.produit.as_str()), "produit orphelin : {}", r.produit);
            for i in &r.ingredients {
                assert!(
                    codes.contains(&i.concept.as_str()),
                    "ingrédient orphelin : {}",
                    i.concept
                );
            }
            // …et tout verbe cité existe dans le registre fermé.
            let verbes: Vec<&str> = r.etapes.iter().map(|e| e.verbe.as_str()).collect();
            crate::verbe::exiger(&verbes).unwrap();
        }
    }

    #[test]
    fn une_declaration_ne_peut_pas_ajouter_un_verbe() {
        let erreur = lire(r#"{ "verbes": [{ "code": "rm-rf" }] }"#)
            .unwrap_err()
            .to_string();
        assert!(erreur.contains("interdite"), "{erreur}");
        assert!(erreur.contains("code relu"), "le refus doit dire où ça se passe");
    }
}
