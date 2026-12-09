//! Test de session **S17** — phase D, tâche d'idéation `archi-arbitrage-table`.
//!
//! « Déclarer pour chaque ingrédient qui sait le livrer et à quel coût — le
//! magasin, un adaptateur, une question posée, ou la puissance de calcul.
//! Solliciter selon le coût — qui se compte en **deux dimensions distinctes**,
//! machine et attention, **jamais additionnées**. »
//!
//! L'attendu du how-how : **« recourir au calcul devient un choix »**. Il ne le
//! devient qu'à une condition — que le calcul puisse passer *devant* une
//! question, ce qu'aucun total ne permettrait, puisqu'un total range toujours le
//! moins cher en premier, et qu'une question ne coûte presque rien à la machine.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, Moment, NouveauFournisseur};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s17_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Arbitrage".into(),
            chemin: format!("/tmp/s17-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn declarer_concepts(db: &Db, codes: &[&str]) {
    for code in codes {
        concept::declarer(
            db,
            &NouveauConcept {
                code: (*code).into(),
                libelle: None,
                description: None,
                ordre: 0,
            },
        )
        .await
        .unwrap();
    }
}

async fn voie(db: &Db, concept: &str, genre: &str, machine: i64, attention: i64) {
    fournisseur::declarer(
        db,
        &NouveauFournisseur {
            concept: concept.into(),
            genre: genre.into(),
            cible: None,
            cout_machine: machine,
            cout_attention: attention,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        },
    )
    .await
    .unwrap();
}

// ── Le coût n'est pas un nombre ─────────────────────────────────────────────

/// Le cœur de la tâche : à somme **égale**, l'ordre n'est pas indifférent, et à
/// somme **inversée**, il ne suit pas le total. Aucun scalaire ne produirait ça.
#[tokio::test]
async fn le_calcul_passe_devant_la_question_malgre_le_total() {
    let db = base().await;
    let p = projet(&db).await;
    declarer_concepts(&db, &["port-dev"]).await;

    // Somme identique (3), natures opposées.
    voie(&db, "port-dev", "calcul", 3, 0).await;
    voie(&db, "port-dev", "question", 0, 3).await;

    let voies = fournisseur::pour(&db, p, "port-dev", Moment::Execution).await.unwrap();
    assert_eq!(voies[0].genre, "calcul", "le calcul n'interrompt personne");
    assert_eq!(voies[1].genre, "question");
    db.close().await;
}

#[tokio::test]
async fn une_question_legere_reste_derriere_un_calcul_lourd() {
    let db = base().await;
    let p = projet(&db).await;
    declarer_concepts(&db, &["port-dev"]).await;

    // Total en faveur de la question (1 contre 2) : elle passe quand même après.
    voie(&db, "port-dev", "question", 0, 1).await;
    voie(&db, "port-dev", "calcul", 2, 0).await;

    let voies = fournisseur::pour(&db, p, "port-dev", Moment::Execution).await.unwrap();
    assert_eq!(voies[0].genre, "calcul");
    db.close().await;
}

#[tokio::test]
async fn a_natures_egales_le_moins_cher_passe_devant() {
    let db = base().await;
    let p = projet(&db).await;
    declarer_concepts(&db, &["port-dev"]).await;

    // Deux voies sans interruption : là, le coût machine tranche.
    voie(&db, "port-dev", "magasin", 0, 0).await;
    voie(&db, "port-dev", "calcul", 2, 0).await;

    let voies = fournisseur::pour(&db, p, "port-dev", Moment::Execution).await.unwrap();
    assert_eq!(voies[0].genre, "magasin");
    db.close().await;
}

// ── Refus à l'écriture ──────────────────────────────────────────────────────

#[tokio::test]
async fn trois_declarations_impossibles_sont_refusees() {
    let db = base().await;
    let _p = projet(&db).await;
    declarer_concepts(&db, &["port-dev"]).await;

    // 1. un concept non déclaré
    assert!(fournisseur::declarer(
        &db,
        &NouveauFournisseur {
            concept: "jamais-declare".into(),
            genre: "calcul".into(),
            cible: None,
            cout_machine: 1,
            cout_attention: 0,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        }
    )
    .await
    .is_err());

    // 2. un genre inconnu — le message nomme les genres déclarés
    let erreur = fournisseur::declarer(
        &db,
        &NouveauFournisseur {
            concept: "port-dev".into(),
            genre: "divination".into(),
            cible: None,
            cout_machine: 0,
            cout_attention: 0,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        },
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(erreur.contains("divination"), "{erreur}");
    assert!(erreur.contains("magasin"), "les genres connus doivent être proposés : {erreur}");

    // 3. un coût hors échelle
    assert!(fournisseur::declarer(
        &db,
        &NouveauFournisseur {
            concept: "port-dev".into(),
            genre: "calcul".into(),
            cible: None,
            cout_machine: 7,
            cout_attention: 0,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        }
    )
    .await
    .is_err());

    assert!(fournisseur::lister(&db).await.unwrap().is_empty());
    db.close().await;
}

#[tokio::test]
async fn redeclarer_corrige_le_cout_sans_dupliquer_la_voie() {
    let db = base().await;
    let p = projet(&db).await;
    declarer_concepts(&db, &["port-dev"]).await;
    voie(&db, "port-dev", "calcul", 1, 0).await;
    voie(&db, "port-dev", "calcul", 3, 0).await;

    let voies = fournisseur::pour(&db, p, "port-dev", Moment::Execution).await.unwrap();
    assert_eq!(voies.len(), 1, "deux avis sans arbitre auraient été un bug");
    assert_eq!(voies[0].cout_machine, 3);
    db.close().await;
}

// ── Le plan : ce qui manque, et par où l'obtenir ────────────────────────────

async fn recette_lancement(db: &Db) {
    declarer_concepts(
        db,
        &["chemin-projet", "commande-lancement", "port-dev", "script-lancement"],
    )
    .await;
    recette::declarer(
        db,
        &NouvelleRecette {
            code: "preparer-lancement".into(),
            libelle: None,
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

#[tokio::test]
async fn le_plan_dit_ce_qui_manque_et_par_ou_l_obtenir() {
    let db = base().await;
    let p = projet(&db).await;
    recette_lancement(&db).await;

    voie(&db, "chemin-projet", "magasin", 0, 0).await;
    voie(&db, "commande-lancement", "question", 0, 2).await;
    voie(&db, "commande-lancement", "calcul", 2, 0).await;
    // `port-dev` n'a aucune voie : c'est une impasse déclarée.

    let plan = fournisseur::plan(&db, p, "preparer-lancement", Moment::Execution)
        .await
        .unwrap();
    assert!(!plan.prete);
    assert_eq!(plan.pistes.len(), 3);
    assert_eq!(plan.pistes[0].concept, "chemin-projet");
    assert_eq!(plan.pistes[1].concept, "commande-lancement");
    // L'ordre à l'intérieur d'une piste : le calcul avant la question.
    assert_eq!(plan.pistes[1].voies[0].genre, "calcul");
    assert_eq!(plan.impasses, vec!["port-dev"]);
    db.close().await;
}

/// « Ne jamais repayer deux fois » : ce qui est connu ne se voit proposer
/// aucune voie.
#[tokio::test]
async fn un_ingredient_connu_ne_se_voit_proposer_aucune_voie() {
    let db = base().await;
    let p = projet(&db).await;
    recette_lancement(&db).await;
    voie(&db, "chemin-projet", "question", 0, 2).await;

    memoire::noter(&db, p, "chemin-projet", "\"C:/dev/solo\"", "saisie")
        .await
        .unwrap();

    let plan = fournisseur::plan(&db, p, "preparer-lancement", Moment::Execution)
        .await
        .unwrap();
    let piste = plan
        .pistes
        .iter()
        .find(|p| p.concept == "chemin-projet")
        .unwrap();
    assert!(piste.connu);
    assert!(
        piste.voies.is_empty(),
        "proposer une voie pour ce qu'on sait déjà, c'est repayer"
    );
    db.close().await;
}

/// Une recette est un fournisseur comme un autre : c'est ce qui rendra la
/// composition possible sans machinerie supplémentaire.
#[tokio::test]
async fn une_recette_peut_etre_declaree_comme_voie() {
    let db = base().await;
    let p = projet(&db).await;
    recette_lancement(&db).await;

    fournisseur::declarer(
        &db,
        &NouveauFournisseur {
            concept: "commande-lancement".into(),
            genre: "recette".into(),
            cible: Some("deduire-commande".into()),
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

    let plan = fournisseur::plan(&db, p, "preparer-lancement", Moment::Execution)
        .await
        .unwrap();
    let piste = plan
        .pistes
        .iter()
        .find(|p| p.concept == "commande-lancement")
        .unwrap();
    assert_eq!(piste.voies[0].genre, "recette");
    assert_eq!(piste.voies[0].cible.as_deref(), Some("deduire-commande"));
    db.close().await;
}

/// Le plan est un **constat**, comme l'état : il ne déclenche rien et ne varie
/// pas d'une exécution à l'autre.
#[tokio::test]
async fn le_plan_est_reproductible_et_n_execute_rien() {
    let db = base().await;
    let p = projet(&db).await;
    recette_lancement(&db).await;
    voie(&db, "chemin-projet", "calcul", 1, 0).await;

    let reference = fournisseur::plan(&db, p, "preparer-lancement", Moment::Execution)
        .await
        .unwrap();
    for _ in 0..5 {
        assert_eq!(
            fournisseur::plan(&db, p, "preparer-lancement", Moment::Execution)
        .await
        .unwrap(),
            reference
        );
    }
    // Rien n'a été écrit en mémoire : router n'est pas solliciter.
    assert!(memoire::lister(&db, p).await.unwrap().is_empty());
    db.close().await;
}

/// Les genres viennent du registre (S8) : en ajouter un ne recompile rien.
#[tokio::test]
async fn un_genre_ajoute_en_base_est_utilisable_aussitot() {
    let db = base().await;
    let p = projet(&db).await;
    declarer_concepts(&db, &["port-dev"]).await;

    solo_core::registre::definir(
        &db,
        &solo_core::registre::NouvelleEntree {
            registre: fournisseur::REGISTRE_GENRE.into(),
            code: "capteur".into(),
            libelle: Some("Capteur".into()),
            description: None,
            ordre: 60,
        },
    )
    .await
    .unwrap();

    voie(&db, "port-dev", "capteur", 1, 0).await;
    assert_eq!(
        fournisseur::pour(&db, p, "port-dev", Moment::Execution).await.unwrap()[0].genre,
        "capteur"
    );
    db.close().await;
}
