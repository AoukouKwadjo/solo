//! Test de session **S26** — dérouler une recette, le dernier maillon.
//!
//! Le cœur déclare, compare, route, demande et rend la main ; il n'exécute pas.
//! Cette session ferme la boucle **dans l'agent**, où vit le runner :
//!
//! ```text
//! recette prête → verbes déroulés → produit écrit en mémoire
//!                                 → ingrédient présent pour la suite
//! ```
//!
//! Quatre vérifications avant le premier geste — prête, capable, arguments
//! résolus, irréversible confirmé — et chacune a son test. La quatrième est la
//! seule qui touche à `security.md` §6, et c'est celle qui doit être la plus
//! difficile à contourner.

use solo_agent::capacites::Capacites;
use solo_agent::execution::{self, Demande};
use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Etape, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s26_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Exécution".into(),
            chemin: format!("/tmp/s26-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn declarer(db: &Db, codes: &[&str]) {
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

async fn recette_de(db: &Db, code: &str, produit: &str, exige: &[&str], etapes: Vec<Etape>) {
    recette::declarer(
        db,
        &NouvelleRecette {
            code: code.into(),
            libelle: None,
            description: None,
            produit: produit.into(),
            ingredients: exige
                .iter()
                .enumerate()
                .map(|(i, c)| Ingredient {
                    concept: (*c).into(),
                    requis: true,
                    ordre: i as i64 + 1,
                })
                .collect(),
            etapes,
            classe: "court".into(),
        },
    )
    .await
    .unwrap();
}

fn etape(verbe: &str, arguments: serde_json::Value) -> Etape {
    Etape {
        verbe: verbe.into(),
        arguments,
        ordre: 0,
    }
}

fn demande(projet_id: i64, code: &str, confirme: bool) -> Demande {
    Demande {
        projet_id,
        code: code.into(),
        confirme,
    }
}

// ── 1. La recette doit être prête ───────────────────────────────────────────

#[tokio::test]
async fn une_recette_qui_manque_d_un_ingredient_ne_se_deroule_pas() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["message", "trace"]).await;
    recette_de(
        &db,
        "dire",
        "trace",
        &["message"],
        vec![etape("noter-valeur", serde_json::json!({}))],
    )
    .await;

    let erreur = execution::executer(&db, &Capacites::machine(), &demande(p, "dire", true))
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("n'est pas prête"), "{erreur}");
    assert!(erreur.contains("message"), "ce qui manque doit être nommé : {erreur}");
    db.close().await;
}

#[tokio::test]
async fn une_recette_sans_enchainement_le_dit() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["trace"]).await;
    recette_de(&db, "vide", "trace", &[], vec![]).await;

    let erreur = execution::executer(&db, &Capacites::machine(), &demande(p, "vide", true))
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("aucun enchaînement"), "{erreur}");
    db.close().await;
}

// ── 2. Ce déploiement doit en être capable ──────────────────────────────────

/// La promesse de S4 — « le serveur ne peut rien exécuter chez personne » — doit
/// tenir jusqu'ici. C'est le test le plus important du fichier après celui de la
/// confirmation.
#[tokio::test]
async fn en_ligne_une_recette_qui_lance_une_commande_est_refusee() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["commande", "trace"]).await;
    recette_de(
        &db,
        "lancer",
        "trace",
        &["commande"],
        vec![etape("lancer-commande", serde_json::json!({ "commande": "commande" }))],
    )
    .await;
    memoire::noter(&db, p, "commande", "\"cmd /c echo bonjour\"", "saisie")
        .await
        .unwrap();

    let erreur = execution::executer(&db, &Capacites::en_ligne(), &demande(p, "lancer", true))
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("capacité"), "{erreur}");
    assert!(erreur.contains("runner"), "{erreur}");
    db.close().await;
}

// ── 4. L'irréversible se confirme ───────────────────────────────────────────

/// Sans confirmation : **rien n'est fait**, et on rend la liste de ce qui le
/// serait. C'est `security.md` §6, appliqué au plus près de l'action.
#[tokio::test]
async fn sans_confirmation_rien_n_est_fait_et_on_dit_quoi() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["commande", "trace"]).await;
    recette_de(
        &db,
        "lancer",
        "trace",
        &["commande"],
        vec![etape("lancer-commande", serde_json::json!({ "commande": "commande" }))],
    )
    .await;
    memoire::noter(&db, p, "commande", "\"cmd /c echo bonjour\"", "saisie")
        .await
        .unwrap();

    let rapport = execution::executer(&db, &Capacites::machine(), &demande(p, "lancer", false))
        .await
        .unwrap();
    assert_eq!(rapport.a_confirmer, vec!["lancer-commande"]);
    assert!(rapport.etapes.is_empty(), "rien ne doit avoir été déroulé");
    assert!(rapport.produit_ecrit.is_none());
    // Et la mémoire n'a pas bougé : le produit n'est pas écrit.
    assert!(memoire::lire(&db, p, "trace").await.unwrap().is_none());
    db.close().await;
}

/// Avec confirmation, la commande tourne vraiment — et **le produit revient en
/// mémoire**. C'est la boucle fermée.
#[tokio::test]
async fn avec_confirmation_la_commande_tourne_et_le_produit_revient() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["commande", "trace"]).await;
    recette_de(
        &db,
        "lancer",
        "trace",
        &["commande"],
        vec![etape("lancer-commande", serde_json::json!({ "commande": "commande" }))],
    )
    .await;
    memoire::noter(&db, p, "commande", "\"cmd /c echo bonjour-de-solo\"", "saisie")
        .await
        .unwrap();

    let rapport = execution::executer(&db, &Capacites::machine(), &demande(p, "lancer", true))
        .await
        .unwrap();
    assert!(rapport.a_confirmer.is_empty());
    assert_eq!(rapport.etapes.len(), 1);
    assert_eq!(rapport.etapes[0].verbe, "lancer-commande");
    // L'étape dit ce qui a **réellement** été fait, arguments résolus.
    assert!(rapport.etapes[0].detail.contains("bonjour-de-solo"));
    assert!(rapport.etapes[0]
        .sortie
        .as_deref()
        .unwrap()
        .contains("bonjour-de-solo"));

    // Le produit est en mémoire, avec son origine : il devient un ingrédient
    // présent pour les recettes suivantes, et ne sera pas repayé.
    let trace = memoire::lire(&db, p, "trace").await.unwrap();
    assert!(trace.unwrap().contains("bonjour-de-solo"));
    let v = memoire::lister(&db, p)
        .await
        .unwrap()
        .into_iter()
        .find(|v| v.concept == "trace")
        .unwrap();
    assert_eq!(v.origine, execution::ORIGINE);
    db.close().await;
}

/// Une recette **sans** verbe irréversible se déroule sans confirmation : la
/// confirmation est une réponse à un danger déclaré, pas une formalité
/// systématique — sinon on la donnerait sans lire.
#[tokio::test]
async fn une_recette_reversible_se_deroule_sans_confirmation() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["note", "trace"]).await;
    recette_de(
        &db,
        "noter",
        "trace",
        &["note"],
        vec![etape(
            "noter-valeur",
            serde_json::json!({ "concept": "note", "valeur": "écrit par la recette" }),
        )],
    )
    .await;
    memoire::noter(&db, p, "note", "\"avant\"", "saisie").await.unwrap();

    let rapport = execution::executer(&db, &Capacites::machine(), &demande(p, "noter", false))
        .await
        .unwrap();
    assert!(rapport.a_confirmer.is_empty());
    assert_eq!(rapport.etapes.len(), 1);
    assert_eq!(
        memoire::lire(&db, p, "note").await.unwrap().as_deref(),
        Some("écrit par la recette")
    );
    db.close().await;
}

// ── 3. Les arguments se résolvent, ou rien ne part ──────────────────────────

/// Un argument nomme un **concept**, pas une valeur. Sans cette résolution, on
/// aurait lancé la commande littérale « commande ».
#[tokio::test]
async fn un_argument_nomme_un_concept_et_non_une_valeur() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["commande", "trace"]).await;
    recette_de(
        &db,
        "lancer",
        "trace",
        &["commande"],
        vec![etape("lancer-commande", serde_json::json!({ "commande": "commande" }))],
    )
    .await;
    memoire::noter(&db, p, "commande", "\"cmd /c echo resolu\"", "saisie")
        .await
        .unwrap();

    let rapport = execution::executer(&db, &Capacites::machine(), &demande(p, "lancer", true))
        .await
        .unwrap();
    // Le détail montre la commande **résolue**, pas le nom du concept.
    assert!(rapport.etapes[0].detail.starts_with("cmd /c echo"));
    assert!(!rapport.etapes[0].detail.starts_with("commande"));
    db.close().await;
}

/// Un verbe déclaré mais pas encore mis en œuvre dans l'agent le **dit**, au
/// lieu d'être ignoré en silence — ce qui aurait donné une recette qui « passe »
/// sans rien faire.
#[tokio::test]
async fn un_verbe_sans_mise_en_oeuvre_le_dit() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["trace"]).await;
    recette_de(
        &db,
        "lire",
        "trace",
        &[],
        vec![etape("lire-secret", serde_json::json!({ "cle": "x" }))],
    )
    .await;

    let erreur = execution::executer(&db, &Capacites::machine(), &demande(p, "lire", true))
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("pas encore de mise en œuvre"), "{erreur}");
    db.close().await;
}
