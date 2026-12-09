//! Test de session **S39** — phase D, tâche `archi-observations-perf`.
//!
//! « Étendre l'auto-audit à la **vitesse et au volume**, à partir des compteurs
//! déjà prévus : opération au-dessus du seuil de sa classe, recette nettement
//! plus lente qu'à son habitude, résolution anormalement large, opération
//! manifestement mal classée — auquel cas **c'est la déclaration qu'il faut
//! corriger, jamais le seuil**. »
//!
//! La dernière proposition est la seule qui compte vraiment. Un audit qui
//! conseille de relever un seuil parce que la mesure le dépasse fait disparaître
//! le problème au lieu de le montrer — et une lenteur qui se normalise est une
//! lenteur que plus personne ne peut signaler (S34). Deux tests de ce fichier ne
//! vérifient rien d'autre que ça.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::mesure::{self, Issue};
use solo_core::observation::{self, DERIVE_FACTEUR};
use solo_core::recette::{self, Etape, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s39_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn declarer_concept(db: &Db, code: &str) {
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

/// Une recette d'un ingrédient, une étape, et la classe qu'on lui donne.
async fn recette_classee(db: &Db, code: &str, classe: &str) {
    declarer_concept(db, &format!("{code}-in")).await;
    declarer_concept(db, &format!("{code}-out")).await;
    recette::declarer(
        db,
        &NouvelleRecette {
            code: code.into(),
            libelle: None,
            description: None,
            produit: format!("{code}-out"),
            classe: classe.into(),
            ingredients: vec![Ingredient {
                concept: format!("{code}-in"),
                requis: true,
                ordre: 1,
            }],
            etapes: vec![Etape {
                ordre: 1,
                verbe: "noter-valeur".into(),
                arguments: serde_json::json!({ "concept": format!("{code}-out"), "valeur": "ok" }),
            }],
        },
    )
    .await
    .unwrap();
}

async fn tourner(db: &Db, code: &str, n: i64, duree_ms: i64) {
    for _ in 0..n {
        mesure::enregistrer(db, mesure::RECETTE, code, Issue::Abouti, duree_ms)
            .await
            .unwrap();
    }
}

async fn detail(db: &Db, genre: &str, sujet: &str) -> Option<String> {
    observation::lister(db)
        .await
        .unwrap()
        .into_iter()
        .find(|o| o.genre == genre && o.sujet == sujet)
        .map(|o| o.detail)
}

// ── Vitesse : la mesure confrontée à la déclaration ─────────────────────────

/// Une recette déclarée « immédiate » qui prend cinq secondes est signalée — et
/// le conseil porte sur **la déclaration**.
#[tokio::test]
async fn une_recette_plus_lente_que_sa_classe_est_signalee() {
    let db = base().await;
    recette_classee(&db, "cloner", "immediat").await;
    tourner(&db, "cloner", 6, 5_000).await;

    let audit = observation::auditer(&db).await.unwrap();
    assert_eq!(audit.operations_au_dessus_du_seuil, 1);

    let d = detail(&db, observation::OPERATION_AU_DESSUS_DU_SEUIL, "cloner")
        .await
        .unwrap();
    assert!(d.contains("5000 ms"), "{d}");
    assert!(d.contains("« long »"), "la classe juste doit être nommée : {d}");
    db.close().await;
}

/// **La garde de la session.** Le conseil vise toujours la déclaration ; jamais
/// le seuil. Un seuil qui suit la mesure s'adapte à la dégradation, et plus rien
/// ne dépasse jamais (`archi-classe-operation`).
#[tokio::test]
async fn le_conseil_vise_la_declaration_jamais_le_seuil() {
    let db = base().await;
    recette_classee(&db, "compiler", "immediat").await;
    recette_classee(&db, "pinger", "long").await;
    tourner(&db, "compiler", 6, 5_000).await;
    tourner(&db, "pinger", 6, 40).await;
    observation::auditer(&db).await.unwrap();

    for o in observation::lister(&db).await.unwrap() {
        let d = o.detail.to_lowercase();
        for complaisance in [
            "augmente le seuil",
            "relève le seuil",
            "releve le seuil",
            "ajuste le seuil",
            "adapte le seuil",
        ] {
            assert!(
                !d.contains(complaisance),
                "l'audit propose « {complaisance} » sur {} : un seuil qui suit la mesure \
                 normalise la lenteur",
                o.sujet
            );
        }
    }

    // Et il dit bien ce qu'il faut corriger.
    let d = detail(&db, observation::OPERATION_AU_DESSUS_DU_SEUIL, "compiler")
        .await
        .unwrap();
    assert!(d.contains("Déclare-la"), "{d}");
    assert!(d.contains("le seuil, lui, ne bouge pas") || d.contains("Le seuil, lui, ne bouge pas"));
    db.close().await;
}

/// L'autre sens compte aussi : déclarée « longue », une recette part en file
/// (S34). Si elle tient en 40 ms, on diffère pour rien et l'attente annoncée à
/// l'écran est fausse.
#[tokio::test]
async fn une_recette_declaree_trop_haut_est_signalee_aussi() {
    let db = base().await;
    recette_classee(&db, "pinger", "long").await;
    tourner(&db, "pinger", 6, 40).await;

    let audit = observation::auditer(&db).await.unwrap();
    assert_eq!(audit.operations_trop_classees, 1);
    assert_eq!(
        audit.operations_au_dessus_du_seuil, 0,
        "elle n'est pas trop lente, elle est mal déclarée"
    );
    let d = detail(&db, observation::OPERATION_TROP_CLASSEE, "pinger")
        .await
        .unwrap();
    assert!(d.contains("« immediat »"), "{d}");
    db.close().await;
}

/// **La dérive se compare à son propre passé, pas à un seuil.** C'est la
/// distinction que l'idéation pose dès `archi-classe-operation` : le seuil dit
/// ce qu'on accepte d'attendre, l'historique dit ce qui a changé.
#[tokio::test]
async fn la_derive_se_compare_a_son_propre_passe() {
    let db = base().await;
    // Classe « longue » : rien ne dépassera aucun seuil, et pourtant il y a bien
    // quelque chose à signaler.
    recette_classee(&db, "deployer", "long").await;
    tourner(&db, "deployer", 6, 1_000).await;

    assert_eq!(
        observation::auditer(&db).await.unwrap().recettes_en_derive,
        0,
        "régulière : rien à dire"
    );

    tourner(&db, "deployer", 1, 9_000).await;
    let audit = observation::auditer(&db).await.unwrap();
    assert_eq!(audit.recettes_en_derive, 1);
    assert_eq!(
        audit.operations_au_dessus_du_seuil, 0,
        "aucun seuil n'est dépassé : la dérive est un autre constat"
    );

    let d = detail(&db, observation::RECETTE_EN_DERIVE, "deployer")
        .await
        .unwrap();
    assert!(d.contains("9000 ms"), "{d}");
    assert!(d.contains("aucun seuil"), "le message doit dire à quoi il compare : {d}");
    db.close().await;
}

/// Un facteur sur de très petites durées ne veut rien dire : passer de 2 ms à
/// 8 ms est un facteur 4 qui ne dérange personne.
#[tokio::test]
async fn une_derive_minuscule_ne_derange_personne() {
    let db = base().await;
    recette_classee(&db, "lire-cache", "immediat").await;
    tourner(&db, "lire-cache", 6, 2).await;
    tourner(&db, "lire-cache", 1, 8).await;

    let audit = observation::auditer(&db).await.unwrap();
    assert_eq!(audit.recettes_en_derive, 0, "un plancher absolu protège du bruit");
    db.close().await;
}

// ── Volume : la résolution que la déclaration engage ────────────────────────

/// Une recette dont le plan dépasse la borne de S35 est signalée **avant** de
/// tourner : son plan serait tronqué, donc ce qui manque en bas de la chaîne ne
/// serait jamais demandé.
#[tokio::test]
async fn une_resolution_trop_large_est_signalee() {
    let db = base().await;
    declarer_concept(&db, "tout").await;
    let mut ingredients = Vec::new();
    for i in 0..solo_core::fournisseur::RESOLUTIONS_MAX + 1 {
        let code = format!("morceau-{i}");
        declarer_concept(&db, &code).await;
        ingredients.push(Ingredient {
            concept: code,
            requis: true,
            ordre: i as i64,
        });
    }
    recette::declarer(
        &db,
        &NouvelleRecette {
            code: "tout-faire".into(),
            libelle: None,
            description: None,
            produit: "tout".into(),
            classe: "court".into(),
            ingredients,
            etapes: vec![Etape {
                ordre: 1,
                verbe: "noter-valeur".into(),
                arguments: serde_json::json!({ "concept": "tout", "valeur": "ok" }),
            }],
        },
    )
    .await
    .unwrap();

    assert_eq!(
        observation::largeur_declaree(&db, "tout-faire").await.unwrap(),
        solo_core::fournisseur::RESOLUTIONS_MAX + 1
    );
    let audit = observation::auditer(&db).await.unwrap();
    assert_eq!(audit.resolutions_larges, 1);

    let d = detail(&db, observation::RESOLUTION_LARGE, "tout-faire")
        .await
        .unwrap();
    assert!(d.contains("tronqué"), "{d}");
    db.close().await;
}

/// Une recette ordinaire n'est pas signalée. Un audit qui signale tout ne
/// signale rien.
#[tokio::test]
async fn une_recette_ordinaire_ne_declenche_rien() {
    let db = base().await;
    recette_classee(&db, "ouvrir", "immediat").await;
    tourner(&db, "ouvrir", 6, 30).await;

    let audit = observation::auditer(&db).await.unwrap();
    assert_eq!(audit.operations_au_dessus_du_seuil, 0);
    assert_eq!(audit.operations_trop_classees, 0);
    assert_eq!(audit.recettes_en_derive, 0);
    assert_eq!(audit.resolutions_larges, 0);
    db.close().await;
}

/// Sans mesure, aucune observation de vitesse. Un audit qui infère la lenteur
/// d'une recette jamais exécutée invente — et une observation fausse est pire
/// qu'aucune.
#[tokio::test]
async fn sans_mesure_l_audit_ne_dit_rien_de_la_vitesse() {
    let db = base().await;
    recette_classee(&db, "jamais-lancee", "immediat").await;

    let audit = observation::auditer(&db).await.unwrap();
    assert_eq!(audit.operations_au_dessus_du_seuil, 0);
    assert_eq!(audit.operations_trop_classees, 0);
    assert_eq!(audit.recettes_en_derive, 0);

    // Et une mesure trop maigre non plus (le seuil de confiance de S38).
    tourner(&db, "jamais-lancee", mesure::OBSERVATIONS_MIN - 1, 9_000).await;
    assert_eq!(
        observation::auditer(&db)
            .await
            .unwrap()
            .operations_au_dessus_du_seuil,
        0
    );
    db.close().await;
}

/// Un problème corrigé disparaît de la liste : sinon elle devient un bruit de
/// fond qu'on cesse de lire. Vaut pour les quatre nouveaux genres.
#[tokio::test]
async fn auditer_dix_fois_ne_multiplie_pas_les_observations() {
    let db = base().await;
    recette_classee(&db, "cloner", "immediat").await;
    tourner(&db, "cloner", 6, 5_000).await;
    for _ in 0..10 {
        observation::auditer(&db).await.unwrap();
    }
    let perf = observation::lister(&db)
        .await
        .unwrap()
        .into_iter()
        .filter(|o| o.genre == observation::OPERATION_AU_DESSUS_DU_SEUIL)
        .count();
    assert_eq!(perf, 1, "dix audits, un constat");
    db.close().await;
}

// ── Les deux prudences que l'idéation demande de consigner ──────────────────

/// « Mesurer coûte une écriture de plus par exécution. » — elle est comptée, et
/// elle est **la seule** : l'audit, lui, n'écrit aucun compteur. Observer ne
/// doit pas modifier ce qui est observé.
#[tokio::test]
async fn l_audit_n_ecrit_aucun_compteur() {
    let db = base().await;
    recette_classee(&db, "cloner", "immediat").await;
    tourner(&db, "cloner", 6, 5_000).await;

    let avant = mesure::lire(&db, mesure::RECETTE, "cloner")
        .await
        .unwrap()
        .unwrap();
    for _ in 0..5 {
        observation::auditer(&db).await.unwrap();
    }
    let apres = mesure::lire(&db, mesure::RECETTE, "cloner")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(avant, apres, "auditer ne doit rien changer aux compteurs");
    db.close().await;
}

/// « Le journal ne doit pas devenir le goulot qu'il est chargé d'observer. » —
/// d'où l'absence d'historique : cent exécutions, une ligne, et la **dernière**
/// durée seule est gardée.
#[tokio::test]
async fn observer_ne_garde_pas_d_historique() {
    let db = base().await;
    tourner(&db, "boucle", 99, 10).await;
    tourner(&db, "boucle", 1, 7_777).await;

    let (lignes,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM mesure")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(lignes, 1, "100 exécutions, une ligne");

    let m = mesure::lire(&db, mesure::RECETTE, "boucle")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(m.executions, 100);
    assert_eq!(m.derniere_duree_ms, 7_777, "seule la dernière est gardée");
    db.close().await;
}

/// Le facteur de dérive est une **constante déclarée**, comme les seuils (S34) :
/// calculé sur la dispersion observée, il s'élargirait à mesure que l'outil se
/// dégrade, jusqu'à ne plus rien signaler.
#[test]
fn le_facteur_de_derive_ne_se_calcule_pas() {
    assert_eq!(DERIVE_FACTEUR, 3);
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/observation.rs"),
    )
    .unwrap();
    assert!(source.contains("pub const DERIVE_FACTEUR: i64 = 3;"));
    let production: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for calcul in ["AVG(", "STDDEV", "percentile"] {
        assert!(
            !production.contains(calcul),
            "« {calcul} » servirait à fabriquer un seuil qui suit la mesure"
        );
    }
}
