//! Test de session **S20** — phase D, tâche d'idéation `archi-questions`.
//!
//! « Afficher les questions et les propositions, recueillir les réponses et les
//! **ranger**. La réponse redevient une source d'entrée ordinaire, donc du
//! contexte pour la fois suivante. C'est la seule capacité qui ne se dégrade sur
//! aucun support. »
//!
//! Trois propriétés, du plus important au moins :
//!
//! 1. **répondre range** — la réponse devient un ingrédient présent, et la
//!    recette qui manquait devient prête. Sans ça, une réponse n'est qu'un
//!    message ;
//! 2. **on ne demande que ce qu'il faut** — rien pour ce qui est connu, rien
//!    pour ce qu'un calcul sait livrer, rien pour une impasse ;
//! 3. **on ne demande pas deux fois** — préparer dix fois ne fait pas dix
//!    questions.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, Moment, NouveauFournisseur};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Ingredient, NouvelleRecette};
use solo_core::sollicitation::{self, NouvelleSollicitation};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s20_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Questions".into(),
            chemin: format!("/tmp/s20-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn declarer(db: &Db, code: &str) {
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

async fn voie(db: &Db, concept: &str, genre: &str, m: i64, a: i64, cible: Option<&str>) {
    fournisseur::declarer(
        db,
        &NouveauFournisseur {
            concept: concept.into(),
            genre: genre.into(),
            cible: cible.map(str::to_string),
            cout_machine: m,
            cout_attention: a,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        },
    )
    .await
    .unwrap();
}

/// Une recette qui exige trois choses : une qu'on connaît, une qu'il faut
/// demander, une qu'un calcul sait livrer.
async fn terrain(db: &Db, projet_id: i64) {
    for c in [
        "chemin-projet",
        "commande-lancement",
        "port-dev",
        "script-lancement",
    ] {
        declarer(db, c).await;
    }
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
                    requis: true,
                    ordre: 3,
                },
            ],
            etapes: vec![],
            classe: "court".into(),
        },
    )
    .await
    .unwrap();

    // chemin-projet : déjà connu.
    memoire::noter(db, projet_id, "chemin-projet", "\"C:/dev/solo\"", "scan")
        .await
        .unwrap();
    // commande-lancement : seule voie = une question, avec sa formulation.
    voie(
        db,
        "commande-lancement",
        "question",
        0,
        2,
        Some("Avec quelle commande lance-t-on ce projet ?"),
    )
    .await;
    // port-dev : un calcul suffit, on ne dérangera personne.
    voie(db, "port-dev", "calcul", 1, 0, None).await;
}

async fn preparer(db: &Db, projet_id: i64) -> Vec<sollicitation::Sollicitation> {
    let plan = fournisseur::plan(db, projet_id, "preparer-lancement", Moment::Repos)
        .await
        .unwrap();
    sollicitation::depuis_plan(db, projet_id, &plan).await.unwrap()
}

// ── 2. On ne demande que ce qu'il faut ──────────────────────────────────────

#[tokio::test]
async fn on_ne_demande_ni_le_connu_ni_ce_que_la_machine_sait_faire() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db, p).await;

    let posees = preparer(&db, p).await;
    assert_eq!(posees.len(), 1, "une seule question méritait d'être posée");
    assert_eq!(posees[0].concept, "commande-lancement");
    // La formulation déclarée sur la voie est reprise telle quelle.
    assert_eq!(posees[0].libelle, "Avec quelle commande lance-t-on ce projet ?");
    assert_eq!(posees[0].recette.as_deref(), Some("preparer-lancement"));
    db.close().await;
}

#[tokio::test]
async fn une_impasse_ne_produit_aucune_question() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db, p).await;
    // `port-dev` avait un calcul ; on le retire → impasse, et personne à qui
    // demander, puisque aucune voie « question » n'est déclarée.
    let voies = fournisseur::pour(&db, p, "port-dev", Moment::Repos).await.unwrap();
    fournisseur::retirer(&db, voies[0].id).await.unwrap();

    let posees = preparer(&db, p).await;
    assert_eq!(posees.len(), 1);
    assert!(posees.iter().all(|s| s.concept != "port-dev"));
    db.close().await;
}

// ── 3. On ne demande pas deux fois ──────────────────────────────────────────

#[tokio::test]
async fn preparer_dix_fois_ne_fait_pas_dix_questions() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db, p).await;

    for _ in 0..10 {
        preparer(&db, p).await;
    }
    let ouvertes = sollicitation::lister(&db, p, Some(sollicitation::OUVERTE))
        .await
        .unwrap();
    assert_eq!(ouvertes.len(), 1);
    db.close().await;
}

// ── 1. Répondre, c'est ranger ───────────────────────────────────────────────

#[tokio::test]
async fn repondre_rend_l_ingredient_present_et_la_recette_prete() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db, p).await;
    memoire::noter(&db, p, "port-dev", "1420", "calcul").await.unwrap();

    let demande = preparer(&db, p).await.remove(0);
    assert!(!recette::etat(&db, p, "preparer-lancement").await.unwrap().prete);

    let close = sollicitation::repondre(&db, demande.id, "\"npm run tauri dev\"")
        .await
        .unwrap();
    assert_eq!(close.statut, sollicitation::REPONDUE);

    // La réponse est devenue un ingrédient présent, indiscernable d'une valeur
    // calculée : c'est ça, « une source d'entrée ordinaire ».
    assert_eq!(
        memoire::lire(&db, p, "commande-lancement").await.unwrap().as_deref(),
        Some("\"npm run tauri dev\"")
    );
    let etat = recette::etat(&db, p, "preparer-lancement").await.unwrap();
    assert!(etat.prete, "la recette devait devenir prête");

    // …et la question ne revient pas au prochain passage.
    assert!(preparer(&db, p).await.is_empty());
    db.close().await;
}

#[tokio::test]
async fn l_origine_de_la_reponse_est_conservee() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db, p).await;

    let demande = preparer(&db, p).await.remove(0);
    sollicitation::repondre(&db, demande.id, "\"npm run dev\"").await.unwrap();

    let connues = memoire::lister(&db, p).await.unwrap();
    let v = connues.iter().find(|v| v.concept == "commande-lancement").unwrap();
    assert_eq!(v.origine, sollicitation::ORIGINE);
    db.close().await;
}

/// Une réponse vide ne range rien : la demande **reste ouverte**. Fermer une
/// question sans valeur perdrait l'information et empêcherait de la reposer.
#[tokio::test]
async fn une_reponse_vide_laisse_la_question_ouverte() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db, p).await;
    let demande = preparer(&db, p).await.remove(0);

    assert!(sollicitation::repondre(&db, demande.id, "   ").await.is_err());
    assert_eq!(
        sollicitation::obtenir(&db, demande.id).await.unwrap().unwrap().statut,
        sollicitation::OUVERTE
    );
    db.close().await;
}

#[tokio::test]
async fn on_ne_repond_pas_deux_fois_a_la_meme_demande() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db, p).await;
    let demande = preparer(&db, p).await.remove(0);

    sollicitation::repondre(&db, demande.id, "\"a\"").await.unwrap();
    let erreur = sollicitation::repondre(&db, demande.id, "\"b\"")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("déjà"), "{erreur}");
    // La première réponse tient.
    assert_eq!(
        memoire::lire(&db, p, "commande-lancement").await.unwrap().as_deref(),
        Some("\"a\"")
    );
    db.close().await;
}

// ── « Pas maintenant » n'est pas un échec ───────────────────────────────────

#[tokio::test]
async fn une_question_refusee_est_conservee_et_ne_revient_pas() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db, p).await;
    let demande = preparer(&db, p).await.remove(0);

    let close = sollicitation::refuser(&db, demande.id).await.unwrap();
    assert_eq!(close.statut, sollicitation::REFUSEE);

    // L'historique la garde…
    let toutes = sollicitation::lister(&db, p, None).await.unwrap();
    assert_eq!(toutes.len(), 1);
    // …et rien ne la rouvre tout seul.
    assert!(sollicitation::lister(&db, p, Some(sollicitation::OUVERTE))
        .await
        .unwrap()
        .is_empty());
    db.close().await;
}

// ── Le vocabulaire reste contrôlé ───────────────────────────────────────────

#[tokio::test]
async fn on_ne_demande_pas_ce_qu_on_ne_saurait_pas_ranger() {
    let db = base().await;
    let p = projet(&db).await;

    // Un concept non déclaré n'a pas de place en mémoire : poser la question
    // reviendrait à promettre de ranger une réponse qui n'irait nulle part.
    assert!(sollicitation::poser(
        &db,
        p,
        &NouvelleSollicitation {
            concept: "jamais-declare".into(),
            libelle: None,
            proposee: None,
            recette: None,
            groupe: None,
            reportable: true,
            reversible: false,
            format: "texte".into(),
            options: String::new(),
        }
    )
    .await
    .is_err());
    db.close().await;
}
