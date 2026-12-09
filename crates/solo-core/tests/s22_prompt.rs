//! Test de session **S22** — phase D, tâche d'idéation `archi-prompt`.
//!
//! « Lorsqu'aucun fournisseur déterministe ne peut livrer un ingrédient,
//! assembler le contexte disponible et le présenter comme une **instruction
//! prête à l'emploi**. Une impasse devient une action utile, et le résultat
//! obtenu est **réécrit en mémoire**. »
//!
//! L'attendu du how-how : **« une impasse devient une action utile »**. Trois
//! propriétés le rendent vrai :
//!
//! 1. l'instruction contient ce qu'il faut pour répondre — le contexte connu,
//!    ce qui manque, et **le format de retour** ;
//! 2. elle est **déterministe** : Solo assemble, il ne rédige pas ;
//! 3. la réponse **revient en mémoire**, et ce qui n'a pas pu être rangé laisse
//!    une trace.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, Moment, NouveauFournisseur};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::prompt;
use solo_core::recette::{self, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s22_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

/// Un projet, une recette à trois ingrédients : un connu, un livrable par une
/// question, un que **personne** ne sait livrer — l'impasse.
async fn terrain(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let p = projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Solo".into(),
            chemin: format!("/tmp/s22-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;

    for c in [
        "chemin-projet",
        "commande-lancement",
        "convention-nommage",
        "script-lancement",
    ] {
        concept::declarer(
            db,
            &NouveauConcept {
                code: c.into(),
                libelle: None,
                description: None,
                ordre: 0,
            },
        )
        .await
        .unwrap();
    }

    recette::declarer(
        db,
        &NouvelleRecette {
            code: "preparer-lancement".into(),
            libelle: None,
            description: None,
            produit: "script-lancement".into(),
            ingredients: ["chemin-projet", "commande-lancement", "convention-nommage"]
                .iter()
                .enumerate()
                .map(|(i, c)| Ingredient {
                    concept: (*c).into(),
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

    memoire::noter(db, p, "chemin-projet", "C:/dev/solo", "scan")
        .await
        .unwrap();
    fournisseur::declarer(
        db,
        &NouveauFournisseur {
            concept: "commande-lancement".into(),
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
    // `convention-nommage` : aucune voie déclarée → impasse.
    p
}

async fn instruction(db: &Db, p: i64) -> prompt::Prompt {
    prompt::pour_recette(db, p, "preparer-lancement", Moment::Repos)
        .await
        .unwrap()
}

// ── 1. L'instruction contient de quoi répondre ──────────────────────────────

#[tokio::test]
async fn l_instruction_porte_le_contexte_le_manque_et_le_format() {
    let db = base().await;
    let p = terrain(&db).await;
    let i = instruction(&db, p).await;

    // Le projet et l'objectif.
    assert!(i.texte.contains("Solo"));
    assert!(i.texte.contains("script-lancement"));
    // Ce qui est déjà connu — pour ne pas faire redécouvrir ce qu'on sait.
    assert!(i.texte.contains("chemin-projet = C:/dev/solo"));
    // Ce qui manque **et que personne ne sait livrer**.
    assert!(i.texte.contains("convention-nommage"));
    // Le format de retour, déclaré dans l'instruction elle-même.
    assert!(i.texte.contains("concept = valeur"));
    db.close().await;
}

/// L'instruction ne couvre **que** les impasses : demander ce qu'une voie
/// déclarée sait livrer contournerait l'arbitrage par la porte de derrière.
#[tokio::test]
async fn l_instruction_ne_reclame_pas_ce_qu_une_voie_sait_livrer() {
    let db = base().await;
    let p = terrain(&db).await;
    let i = instruction(&db, p).await;

    assert_eq!(i.vises, vec!["convention-nommage"]);
    // `commande-lancement` a une question déclarée : elle ne passe pas par là.
    let sous_manque = i.texte.split("qu'aucune voie déclarée").nth(1).unwrap();
    assert!(!sous_manque.contains("commande-lancement"));
    db.close().await;
}

// ── 2. Solo assemble, il ne rédige pas ──────────────────────────────────────

#[tokio::test]
async fn deux_fabrications_donnent_le_meme_texte() {
    let db = base().await;
    let p = terrain(&db).await;

    let a = instruction(&db, p).await;
    for _ in 0..4 {
        assert_eq!(instruction(&db, p).await, a, "le texte doit être une pure fonction");
    }
    db.close().await;
}

#[tokio::test]
async fn le_texte_suit_l_etat_de_la_memoire() {
    let db = base().await;
    let p = terrain(&db).await;
    let avant = instruction(&db, p).await;

    memoire::noter(&db, p, "commande-lancement", "npm run tauri dev", "question")
        .await
        .unwrap();
    let apres = instruction(&db, p).await;

    assert_ne!(avant.texte, apres.texte);
    assert!(apres.texte.contains("commande-lancement = npm run tauri dev"));
    db.close().await;
}

// ── 3. La réponse revient en mémoire ────────────────────────────────────────

#[tokio::test]
async fn la_reponse_est_rangee_et_la_recette_avance() {
    let db = base().await;
    let p = terrain(&db).await;
    let i = instruction(&db, p).await;

    let rangement = prompt::ranger(&db, p, &i, "convention-nommage = kebab-case\n")
        .await
        .unwrap();
    assert_eq!(rangement.ranges, vec!["convention-nommage"]);
    assert!(rangement.ignorees.is_empty());

    assert_eq!(
        memoire::lire(&db, p, "convention-nommage").await.unwrap().as_deref(),
        Some("kebab-case")
    );
    // L'ingrédient n'est plus une impasse : le plan a changé de forme.
    let plan = fournisseur::plan(&db, p, "preparer-lancement", Moment::Repos)
        .await
        .unwrap();
    assert!(plan.impasses.is_empty());
    db.close().await;
}

#[tokio::test]
async fn l_origine_dit_d_ou_vient_la_valeur() {
    let db = base().await;
    let p = terrain(&db).await;
    let i = instruction(&db, p).await;
    prompt::ranger(&db, p, &i, "convention-nommage = kebab-case").await.unwrap();

    let v = memoire::lister(&db, p)
        .await
        .unwrap()
        .into_iter()
        .find(|v| v.concept == "convention-nommage")
        .unwrap();
    assert_eq!(v.origine, prompt::ORIGINE);
    db.close().await;
}

/// Une réponse bavarde ne doit pas pouvoir écrire n'importe où : seuls les
/// concepts que l'instruction visait sont acceptés. Sinon un texte libre
/// déciderait de l'état du projet.
#[tokio::test]
async fn une_reponse_hors_sujet_n_entre_pas_et_laisse_une_trace() {
    let db = base().await;
    let p = terrain(&db).await;
    let i = instruction(&db, p).await;

    let rangement = prompt::ranger(
        &db,
        p,
        &i,
        "Bien sûr ! Voici :\n\
         convention-nommage = kebab-case\n\
         chemin-projet = /autre/chemin\n\
         commande-lancement =\n",
    )
    .await
    .unwrap();

    assert_eq!(rangement.ranges, vec!["convention-nommage"]);
    assert_eq!(rangement.ignorees.len(), 3, "la phrase, le hors-sujet, le vide");

    // La valeur déjà connue n'a pas été écrasée par une réponse bavarde.
    assert_eq!(
        memoire::lire(&db, p, "chemin-projet").await.unwrap().as_deref(),
        Some("C:/dev/solo")
    );
    // Et chaque ligne perdue est consignée, avec ce qu'il aurait fallu écrire.
    let anomalies = solo_core::anomalie::lister(&db, p).await.unwrap();
    assert_eq!(
        anomalies
            .iter()
            .filter(|a| a.genre == prompt::REPONSE_HORS_VOCABULAIRE)
            .count(),
        3
    );
    assert!(anomalies
        .iter()
        .any(|a| a.detail.contains("convention-nommage")));
    db.close().await;
}

#[tokio::test]
async fn une_reponse_vide_ne_range_rien_et_ne_casse_rien() {
    let db = base().await;
    let p = terrain(&db).await;
    let i = instruction(&db, p).await;

    let rangement = prompt::ranger(&db, p, &i, "\n   \n").await.unwrap();
    assert!(rangement.ranges.is_empty());
    assert!(rangement.ignorees.is_empty(), "des lignes vides ne sont pas des erreurs");
    assert_eq!(solo_core::anomalie::compter(&db, p).await.unwrap(), 0);
    db.close().await;
}
