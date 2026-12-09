//! Test de session **S16** — phase D, tâche d'idéation `archi-recette`.
//!
//! « Formaliser un enchaînement nommé qui énumère à l'avance ce dont il a besoin
//! et ce qu'il produit. C'est ce qui rend l'absence d'une information
//! **constatable par simple comparaison**, sans qu'aucune compréhension
//! n'intervienne. »
//!
//! L'attendu du how-how est en cinq mots : **« l'absence se constate par
//! comparaison »**. Tout ce fichier tourne autour de ça :
//!
//! - la comparaison est une **soustraction** entre deux listes de codes ;
//! - elle est **reproductible** — mêmes déclarations, même mémoire, même verdict ;
//! - elle ne peut porter que sur du **vocabulaire déclaré**, sinon deux listes
//!   de codes libres ne se soustraient pas, elles se ratent.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s16_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Recettes".into(),
            chemin: format!("/tmp/s16-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

/// Le vocabulaire d'un cas réaliste : préparer le lancement d'un projet.
async fn vocabulaire(db: &Db) {
    for code in [
        "chemin-projet",
        "gestionnaire-paquets",
        "commande-lancement",
        "port-dev",
        "script-lancement",
    ] {
        concept::declarer(
            db,
            &NouveauConcept {
                code: code.into(),
                libelle: None,
                description: None,
                ordre: 0,
            },
        )
        .await
        .unwrap();
    }
}

async fn recette_lancement(db: &Db) {
    recette::declarer(
        db,
        &NouvelleRecette {
            code: "preparer-lancement".into(),
            libelle: Some("Préparer le lancement".into()),
            description: None,
            produit: "script-lancement".into(),
            ingredients: vec![
                Ingredient {
                    concept: "chemin-projet".into(),
                    requis: true,
                    ordre: 1,
                },
                Ingredient {
                    concept: "commande-lancement".into(),
                    requis: true,
                    ordre: 2,
                },
                Ingredient {
                    concept: "port-dev".into(),
                    requis: false,
                    ordre: 3,
                },
            ],
            etapes: vec![],
            classe: "court".into(),
        },
    )
    .await
    .unwrap();
}

// ── L'absence se constate par comparaison ───────────────────────────────────

#[tokio::test]
async fn ce_qui_manque_se_constate_sans_rien_comprendre() {
    let db = base().await;
    let p = projet(&db).await;
    vocabulaire(&db).await;
    recette_lancement(&db).await;

    // Rien de connu : tout ce qui est requis manque.
    let etat = recette::etat(&db, p, "preparer-lancement").await.unwrap();
    assert_eq!(etat.manquants, vec!["chemin-projet", "commande-lancement"]);
    assert_eq!(etat.manquants_facultatifs, vec!["port-dev"]);
    assert!(etat.presents.is_empty());
    assert!(!etat.prete);
    assert!(!etat.produit_connu);

    // On apprend une valeur : elle bascule d'une liste à l'autre, sans plus.
    memoire::noter(&db, p, "chemin-projet", "\"C:/dev/solo\"", "saisie")
        .await
        .unwrap();
    let etat = recette::etat(&db, p, "preparer-lancement").await.unwrap();
    assert_eq!(etat.presents, vec!["chemin-projet"]);
    assert_eq!(etat.manquants, vec!["commande-lancement"]);
    assert!(!etat.prete);

    // Le dernier requis : la recette devient prête, et le facultatif manque
    // toujours — il appauvrit, il n'empêche pas.
    memoire::noter(&db, p, "commande-lancement", "\"npm run tauri dev\"", "saisie")
        .await
        .unwrap();
    let etat = recette::etat(&db, p, "preparer-lancement").await.unwrap();
    assert!(etat.prete);
    assert_eq!(etat.manquants_facultatifs, vec!["port-dev"]);
    db.close().await;
}

/// Même déclaration, même mémoire, même verdict — dix fois de suite. C'est la
/// propriété qui autorise à parler de décision « déterministe ».
#[tokio::test]
async fn le_meme_constat_donne_toujours_le_meme_verdict() {
    let db = base().await;
    let p = projet(&db).await;
    vocabulaire(&db).await;
    recette_lancement(&db).await;
    memoire::noter(&db, p, "chemin-projet", "\"x\"", "saisie")
        .await
        .unwrap();

    let reference = recette::etat(&db, p, "preparer-lancement").await.unwrap();
    for _ in 0..9 {
        assert_eq!(
            recette::etat(&db, p, "preparer-lancement").await.unwrap(),
            reference
        );
    }
    db.close().await;
}

#[tokio::test]
async fn la_memoire_est_propre_a_chaque_projet() {
    let db = base().await;
    let a = projet(&db).await;
    let b = projet(&db).await;
    vocabulaire(&db).await;
    recette_lancement(&db).await;

    memoire::noter(&db, a, "chemin-projet", "\"/a\"", "saisie")
        .await
        .unwrap();

    assert_eq!(
        recette::etat(&db, a, "preparer-lancement").await.unwrap().presents,
        vec!["chemin-projet"]
    );
    assert!(recette::etat(&db, b, "preparer-lancement")
        .await
        .unwrap()
        .presents
        .is_empty());
    db.close().await;
}

/// Le produit déjà connu : exécuter serait repayer. Le constat le dit ; ce qu'on
/// en fait appartient à l'arbitrage (`archi-arbitrage-table`).
#[tokio::test]
async fn un_produit_deja_connu_se_signale() {
    let db = base().await;
    let p = projet(&db).await;
    vocabulaire(&db).await;
    recette_lancement(&db).await;

    assert!(!recette::etat(&db, p, "preparer-lancement").await.unwrap().produit_connu);
    memoire::noter(&db, p, "script-lancement", "\"deja calcule\"", "calcul")
        .await
        .unwrap();
    assert!(recette::etat(&db, p, "preparer-lancement").await.unwrap().produit_connu);
    db.close().await;
}

// ── Refus à l'écriture : la comparaison n'a de sens qu'en vocabulaire déclaré ─

#[tokio::test]
async fn une_recette_qui_vise_un_concept_inconnu_est_refusee() {
    let db = base().await;
    vocabulaire(&db).await;

    let erreur = recette::declarer(
        &db,
        &NouvelleRecette {
            code: "preparer-lancement".into(),
            libelle: None,
            description: None,
            produit: "script-lancement".into(),
            ingredients: vec![Ingredient {
                concept: "variable-env".into(), // jamais déclaré
                requis: true,
                ordre: 0,
            }],
            etapes: vec![],
            classe: "court".into(),
        },
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(erreur.contains("variable-env"), "{erreur}");

    // Rien n'a été écrit : le refus est à l'écriture, pas à l'exécution.
    assert!(recette::lister(&db).await.unwrap().is_empty());
    db.close().await;
}

#[tokio::test]
async fn un_produit_non_declare_rendrait_la_recette_introuvable() {
    let db = base().await;
    vocabulaire(&db).await;

    // Le blocage noté par le mindmap : « suppose que toute recette déclare son
    // produit en vocabulaire contrôlé, sinon elle est invisible ».
    assert!(recette::declarer(
        &db,
        &NouvelleRecette {
            code: "sans-produit-connu".into(),
            libelle: None,
            description: None,
            produit: "quelque-chose".into(),
            ingredients: vec![],
            etapes: vec![],
            classe: "court".into(),
        }
    )
    .await
    .is_err());
    db.close().await;
}

#[tokio::test]
async fn une_valeur_vide_n_est_pas_une_presence() {
    let db = base().await;
    let p = projet(&db).await;
    vocabulaire(&db).await;

    // Sinon « présent mais vide » compterait comme présent, et la comparaison
    // cesserait de vouloir dire quelque chose.
    assert!(memoire::noter(&db, p, "port-dev", "   ", "saisie").await.is_err());
    // Et une valeur rangée sous un code inventé serait invisible à toute recette.
    assert!(memoire::noter(&db, p, "inconnu", "\"x\"", "saisie").await.is_err());
    assert!(memoire::lister(&db, p).await.unwrap().is_empty());
    db.close().await;
}

// ── Une déclaration dit ce qui est, pas ce qu'on ajoute ─────────────────────

#[tokio::test]
async fn redeclarer_remplace_les_ingredients() {
    let db = base().await;
    vocabulaire(&db).await;
    recette_lancement(&db).await;

    recette::declarer(
        &db,
        &NouvelleRecette {
            code: "preparer-lancement".into(),
            libelle: None,
            description: None,
            produit: "script-lancement".into(),
            ingredients: vec![Ingredient {
                concept: "chemin-projet".into(),
                requis: true,
                ordre: 0,
            }],
            etapes: vec![],
            classe: "court".into(),
        },
    )
    .await
    .unwrap();

    let r = recette::obtenir(&db, "preparer-lancement").await.unwrap().unwrap();
    assert_eq!(r.ingredients.len(), 1, "l'exigence retirée doit disparaître");
    assert_eq!(r.ingredients[0].concept, "chemin-projet");
    db.close().await;
}

#[tokio::test]
async fn oublier_rouvre_la_question() {
    let db = base().await;
    let p = projet(&db).await;
    vocabulaire(&db).await;
    recette_lancement(&db).await;
    for c in ["chemin-projet", "commande-lancement"] {
        memoire::noter(&db, p, c, "\"x\"", "saisie").await.unwrap();
    }
    assert!(recette::etat(&db, p, "preparer-lancement").await.unwrap().prete);

    memoire::oublier(&db, p, "commande-lancement").await.unwrap();
    let etat = recette::etat(&db, p, "preparer-lancement").await.unwrap();
    assert!(!etat.prete);
    assert_eq!(etat.manquants, vec!["commande-lancement"]);
    db.close().await;
}

/// Le crochet de la tâche suivante : savoir **qui produit** un concept. C'est ce
/// qui fera d'une recette un fournisseur (`archi-recette-fournisseur`), sans
/// machinerie supplémentaire.
#[tokio::test]
async fn on_peut_demander_qui_sait_produire_un_concept() {
    let db = base().await;
    vocabulaire(&db).await;
    recette_lancement(&db).await;

    let productrices = recette::productrices_de(&db, "script-lancement").await.unwrap();
    assert_eq!(productrices.len(), 1);
    assert_eq!(productrices[0].recette.code, "preparer-lancement");
    assert!(recette::productrices_de(&db, "port-dev").await.unwrap().is_empty());

    // Une recette retirée cesse d'être un fournisseur, sans disparaître.
    recette::retirer(&db, "preparer-lancement").await.unwrap();
    assert!(recette::productrices_de(&db, "script-lancement")
        .await
        .unwrap()
        .is_empty());
    assert!(recette::obtenir(&db, "preparer-lancement").await.unwrap().is_some());
    db.close().await;
}

#[tokio::test]
async fn une_recette_inconnue_est_une_erreur_lisible() {
    let db = base().await;
    let p = projet(&db).await;
    let erreur = recette::etat(&db, p, "jamais-vue").await.unwrap_err().to_string();
    assert!(erreur.contains("jamais-vue"), "{erreur}");
    db.close().await;
}
