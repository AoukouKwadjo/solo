//! Test de session **S7** — phase D, tâche d'idéation `archi-id-decouplage-chemin`.
//!
//! « Ramener la dérivation du type et de la clé depuis le chemin au rang de
//! simple **adaptateur d'entrée**, au lieu d'une règle du modèle. C'est ce qui
//! autorise une source sans nom de fichier à entrer sans exception ni
//! contournement. »
//!
//! Deux natures de preuve, et il faut les deux :
//!
//! - **de comportement** — ce qu'un chemin ne saurait pas exprimer entre quand
//!   même : une clé qu'aucun nom de fichier ne pourrait porter, et l'absence
//!   totale de clé ;
//! - **de structure** — le modèle ne mentionne plus le chemin. Sans cette
//!   seconde mesure, la règle reviendrait par la première fonction pressée qui
//!   « aurait juste besoin du chemin ». C'est le même garde-fou que
//!   `s1_coeur_sans_tauri`, appliqué à une autre frontière.

use serde_json::json;

use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::provenance::Provenance;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s7_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db, chemin: &str) -> i64 {
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Découplage".into(),
            chemin: chemin.into(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn une_cle_qu_aucun_nom_de_fichier_ne_pourrait_porter() {
    // Tant que la clé venait d'un nom de fichier, elle héritait sans le dire des
    // interdits du système : pas de `/`, pas de `:` sous Windows, pas de `*`.
    // Une source qui n'a pas de fichier ne doit pas subir ces limites.
    let db = base().await;
    let p = projet(&db, "/tmp/s7-cle").await;

    let impossibles = ["a/b", "C:*?", "clé avec espaces", "point.final."];
    for (i, cle) in impossibles.iter().enumerate() {
        projets::ingerer_element(
            &db,
            p,
            "note",
            Some(cle),
            &json!({ "corps": format!("n{i}") }),
            &Provenance::saisie(),
        )
        .await
        .unwrap_or_else(|e| panic!("clé {cle:?} refusée : {e}"));
    }

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), impossibles.len());
    for cle in impossibles {
        assert!(
            elements.iter().any(|e| e.cle.as_deref() == Some(cle)),
            "clé perdue ou altérée : {cle:?}"
        );
    }
    db.close().await;
}

#[tokio::test]
async fn un_element_peut_n_avoir_aucune_cle() {
    // Pas de fichier, donc pas de nom de fichier, donc pas de clé. Le modèle
    // doit l'accepter : l'identité, c'est `uid`, pas la clé.
    let db = base().await;
    let p = projet(&db, "/tmp/s7-sans-cle").await;

    projets::ingerer_element(
        &db,
        p,
        "note",
        None,
        &json!({ "corps": "anonyme" }),
        &Provenance::saisie(),
    )
    .await
    .unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 1);
    assert_eq!(elements[0].cle, None);
    assert!(!elements[0].uid.is_empty(), "l'identité ne dépend pas de la clé");
    db.close().await;
}

/// Le code du module, commentaires et bloc de tests retirés.
fn code_du_modele() -> String {
    let source = include_str!("../src/projects/service/connaissance.rs");
    // Le module de tests a le droit de parler de fichiers (il en crée).
    let sans_tests = source.split("#[cfg(test)]").next().unwrap_or(source);
    sans_tests
        .lines()
        .map(str::trim_start)
        .filter(|l| !l.starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn le_modele_ne_mentionne_plus_le_chemin() {
    // Une règle de structure qu'on ne mesure pas revient toujours : il suffit
    // d'une fonction qui « aurait juste besoin du chemin ». Ce test est la
    // mesure. S'il casse, la question n'est pas de l'assouplir mais de se
    // demander pourquoi le modèle a rouvert cette porte.
    let code = code_du_modele();
    for interdit in ["Path", "PathBuf", "std::fs", "read_to_string", "read_dir"] {
        assert!(
            !code.contains(interdit),
            "`{interdit}` est réapparu dans le modèle de connaissance — \
             la dérivation depuis le chemin appartient à `adaptateur_fichier`"
        );
    }
}

#[test]
fn l_adaptateur_fichier_est_le_seul_a_deriver_depuis_un_chemin() {
    // Le pendant du test précédent : la logique n'a pas disparu, elle a
    // déménagé. Sans cette vérification, supprimer la dérivation ferait passer
    // le test du dessus au vert pour la pire des raisons.
    let adaptateur = include_str!("../src/projects/service/adaptateur_fichier.rs");
    assert!(
        adaptateur.contains("fn type_depuis_chemin"),
        "la dérivation chemin → (type, clé) doit vivre dans l'adaptateur"
    );
    assert!(
        adaptateur.contains("Path"),
        "l'adaptateur, lui, a parfaitement le droit de connaître les chemins"
    );
}

#[tokio::test]
async fn l_adaptateur_fichier_donne_le_meme_resultat_qu_avant() {
    // Non-régression : déplacer du code ne doit rien changer à ce qu'il produit.
    let db = base().await;
    let dossier = std::env::temp_dir().join(format!("solo_s7_f_{}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    let sous = dossier.join(".solo").join("stack");
    std::fs::create_dir_all(&sous).unwrap();
    let fichier = sous.join("technologie.md");
    std::fs::write(&fichier, "::: analyse\n---\ncode: s7\n---\nContenu.\n:::\n").unwrap();

    let p = projet(&db, &dossier.to_string_lossy()).await;
    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy())
        .await
        .unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    let racine = &elements[0];
    // `stack/technologie.md` → type `stack-technologie`, la règle historique.
    assert_eq!(racine.type_code, "stack-technologie");
    assert_eq!(racine.source, "fichier");

    let _ = std::fs::remove_dir_all(&dossier);
    db.close().await;
}
