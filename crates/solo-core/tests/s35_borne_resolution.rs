//! Test de session **S35** — phase D, tâche `archi-borne-resolution`.
//!
//! « Majorer le nombre de résolutions qu'une **seule demande** peut engager,
//! quelle que soit leur répartition entre **profondeur et largeur**. La garde
//! existante ne borne que la profondeur : trois étages à trois ingrédients
//! autorisent jusqu'à vingt-sept résolutions, dont chacune peut solliciter un
//! fournisseur coûteux. »
//!
//! C'est l'angle mort de S25 : une recette **plate** à quarante ingrédients
//! passe la garde de profondeur sans difficulté — elle n'a qu'un étage.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, Moment, NouveauFournisseur, RESOLUTIONS_MAX};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s35_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Borne".into(),
            chemin: format!("/tmp/s35-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn declarer(db: &Db, codes: &[String]) {
    for code in codes {
        concept::declarer(
            db,
            &NouveauConcept {
                code: code.clone(),
                libelle: None,
                description: None,
                ordre: 0,
            },
        )
        .await
        .unwrap();
    }
}

async fn voie_question(db: &Db, concept: &str) {
    fournisseur::declarer(
        db,
        &NouveauFournisseur {
            concept: concept.into(),
            genre: "question".into(),
            cible: None,
            cout_machine: 0,
            cout_attention: 1,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        },
    )
    .await
    .unwrap();
}

/// Une recette **plate** de `n` ingrédients : un seul étage, donc invisible pour
/// la garde de profondeur.
async fn recette_large(db: &Db, n: usize) {
    let mut codes: Vec<String> = (0..n).map(|i| format!("c{i}")).collect();
    codes.push("produit".into());
    declarer(db, &codes).await;
    for c in codes.iter().take(n) {
        voie_question(db, c).await;
    }
    recette::declarer(
        db,
        &NouvelleRecette {
            code: "large".into(),
            libelle: None,
            description: None,
            produit: "produit".into(),
            ingredients: (0..n)
                .map(|i| Ingredient {
                    concept: format!("c{i}"),
                    requis: true,
                    ordre: i as i64 + 1,
                })
                .collect(),
            etapes: vec![],
            classe: "court".into(),
        },
    )
    .await
    .unwrap();
}

// ── La largeur, l'angle mort de la garde de profondeur ──────────────────────

/// **Le cœur de la tâche.** Une recette plate à quarante ingrédients ne dépasse
/// aucune profondeur — et engagerait quarante résolutions.
#[tokio::test]
async fn une_recette_large_est_bornee_alors_qu_elle_n_a_qu_un_etage() {
    let db = base().await;
    let p = projet(&db).await;
    recette_large(&db, 40).await;

    let plan = fournisseur::plan(&db, p, "large", Moment::Repos).await.unwrap();
    assert!(plan.tronque, "quarante ingrédients doivent toucher la borne");
    assert_eq!(plan.resolutions, RESOLUTIONS_MAX);
    assert!(plan.pistes.len() <= RESOLUTIONS_MAX + 1);

    // La raison est **dite** : un plan tronqué sans raison laisse chercher.
    let raison = plan.raison_troncature.unwrap();
    assert!(raison.contains("borne de résolutions"), "{raison}");
    assert!(raison.contains("trop de travail"), "{raison}");
    db.close().await;
}

/// Une recette raisonnable n'est pas gênée : une borne qui mord sur les cas
/// normaux finit contournée.
#[tokio::test]
async fn une_recette_ordinaire_n_est_pas_bornee() {
    let db = base().await;
    let p = projet(&db).await;
    recette_large(&db, 3).await;

    let plan = fournisseur::plan(&db, p, "large", Moment::Repos).await.unwrap();
    assert!(!plan.tronque);
    assert_eq!(plan.raison_troncature, None);
    assert_eq!(plan.resolutions, 3);
    db.close().await;
}

/// Le compteur est **publié** : c'est ce qui rend la largeur observable, et la
/// borne vérifiable. Sans lui, « borné » serait une affirmation.
#[tokio::test]
async fn le_nombre_de_resolutions_est_publie() {
    let db = base().await;
    let p = projet(&db).await;
    recette_large(&db, 5).await;

    let plan = fournisseur::plan(&db, p, "large", Moment::Repos).await.unwrap();
    assert_eq!(plan.resolutions, 5, "une par ingrédient manquant");

    // Ce qui est déjà connu ne consomme rien : on ne paie pas ce qu'on sait.
    solo_core::memoire::noter(&db, p, "c0", "\"x\"", "saisie").await.unwrap();
    let plan = fournisseur::plan(&db, p, "large", Moment::Repos).await.unwrap();
    assert_eq!(plan.resolutions, 4);
    db.close().await;
}

// ── La borne compte à travers les étages ────────────────────────────────────

/// « Quelle que soit leur répartition entre profondeur et largeur » : le budget
/// est **partagé** entre un plan et ses sous-plans, pas remis à zéro à chaque
/// étage.
#[tokio::test]
async fn le_budget_est_partage_entre_les_etages() {
    let db = base().await;
    let p = projet(&db).await;

    // Deux recettes de cinq ingrédients, la seconde nourrissant la première :
    // 5 + 5 + 1 dépasse la borne sans qu'aucun étage ne soit profond.
    let mut codes: Vec<String> = (0..10).map(|i| format!("c{i}")).collect();
    codes.push("intermediaire".into());
    codes.push("produit".into());
    declarer(&db, &codes).await;
    for c in codes.iter().take(10) {
        voie_question(&db, c).await;
    }

    for (code, produit, debut) in [("basse", "intermediaire", 0), ("haute", "produit", 5)] {
        let mut ingredients: Vec<Ingredient> = (debut..debut + 5)
            .map(|i| Ingredient {
                concept: format!("c{i}"),
                requis: true,
                ordre: i as i64 + 1,
            })
            .collect();
        if code == "haute" {
            ingredients.push(Ingredient {
                concept: "intermediaire".into(),
                requis: true,
                ordre: 99,
            });
        }
        recette::declarer(
            &db,
            &NouvelleRecette {
                code: code.into(),
                libelle: None,
                description: None,
                produit: produit.into(),
                ingredients,
                etapes: vec![],
                classe: "court".into(),
            },
        )
        .await
        .unwrap();
    }
    fournisseur::declarer(
        &db,
        &NouveauFournisseur {
            concept: "intermediaire".into(),
            genre: "recette".into(),
            cible: Some("basse".into()),
            cout_machine: 1,
            cout_attention: 0,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        },
    )
    .await
    .unwrap();

    let plan = fournisseur::plan(&db, p, "haute", Moment::Repos).await.unwrap();
    assert!(
        plan.resolutions <= RESOLUTIONS_MAX,
        "le budget doit être partagé, eu {} résolutions",
        plan.resolutions
    );
    db.close().await;
}

// ── La raison, toujours dite ────────────────────────────────────────────────

/// Trois causes de troncature, trois raisons distinctes. Avant cette session,
/// `tronque` était un booléen : on savait qu'il manquait quelque chose, pas
/// **quoi**.
#[tokio::test]
async fn chaque_troncature_dit_laquelle() {
    let db = base().await;
    let p = projet(&db).await;
    recette_large(&db, 40).await;

    let plan = fournisseur::plan(&db, p, "large", Moment::Repos).await.unwrap();
    let raison = plan.raison_troncature.unwrap();
    // Ici c'est la largeur, pas la profondeur — et le message le dit.
    assert!(raison.contains("borne de résolutions"));
    assert!(!raison.contains("profondeur"));
    db.close().await;
}

/// Le socle livré reste **loin** de la borne : une déclaration qui la frôlerait
/// serait un signal, pas une fatalité.
#[tokio::test]
async fn le_socle_embarque_reste_loin_de_la_borne() {
    let db = base().await;
    solo_core::socle::amorcer(&db).await.unwrap();
    let p = projet(&db).await;

    for code in ["preparer-lancement", "situer-le-depot"] {
        let plan = fournisseur::plan(&db, p, code, Moment::Repos).await.unwrap();
        assert!(!plan.tronque, "{code} touche la borne");
        assert!(
            plan.resolutions * 2 <= RESOLUTIONS_MAX,
            "{code} consomme {} sur {RESOLUTIONS_MAX} : trop près",
            plan.resolutions
        );
    }
    db.close().await;
}
