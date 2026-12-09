//! Test de session **S29** — phase D, tâche `archi-declencheur`.
//!
//! « Déclarer **en donnée** une condition et la recette qu'elle lance. Ajouter
//! « le marketing recadre quand la cible bouge » devient **une ligne**, sans
//! qu'aucun domaine n'ait besoin de code ni ne surveille quoi que ce soit. »
//!
//! Le point de contrôle que le workflow du thème pose est une question :
//! *« l'orchestrateur mentionne-t-il un domaine ? Si oui, la consolidation a
//! échoué. »* Le test structurel de ce fichier y répond.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::declencheur::{self, NouveauDeclencheur};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s29_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Déclencheurs".into(),
            chemin: format!("/tmp/s29-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

/// Le décor : un concept, une recette qui l'exige, rien de connu.
async fn terrain(db: &Db) {
    for code in ["cible", "message"] {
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
    recette::declarer(
        db,
        &NouvelleRecette {
            code: "recadrer-le-marketing".into(),
            libelle: None,
            description: None,
            produit: "message".into(),
            ingredients: vec![Ingredient {
                concept: "cible".into(),
                requis: true,
                ordre: 1,
            }],
            etapes: vec![],
            classe: "court".into(),
        },
    )
    .await
    .unwrap();
}

async fn declencheur_de(
    db: &Db,
    code: &str,
    condition: &str,
    sujet: &str,
) -> solo_core::error::AppResult<()> {
    declencheur::declarer(
        db,
        &NouveauDeclencheur {
            code: code.into(),
            libelle: None,
            condition: condition.into(),
            sujet: sujet.into(),
            recette: "recadrer-le-marketing".into(),
        },
    )
    .await
    .map(|_| ())
}

// ── « Une ligne, sans code » ────────────────────────────────────────────────

/// La phrase de l'idéation, littéralement : *le marketing recadre quand la cible
/// bouge*. Une ligne, aucun code de domaine, aucune surveillance à écrire.
#[tokio::test]
async fn le_marketing_recadre_quand_la_cible_bouge() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db).await;
    declencheur_de(&db, "marketing-si-cible", "concept-connu", "cible")
        .await
        .unwrap();

    // La cible n'est pas connue : rien ne se déclenche.
    assert!(declencheur::evaluer(&db, p).await.unwrap().is_empty());

    // Elle le devient — et le déclencheur est satisfait, sans qu'aucun code du
    // marketing n'ait rien surveillé.
    memoire::noter(&db, p, "cible", "\"les dev solo\"", "saisie").await.unwrap();
    let satisfaits = declencheur::evaluer(&db, p).await.unwrap();
    assert_eq!(satisfaits.len(), 1);
    assert_eq!(satisfaits[0].declencheur, "marketing-si-cible");
    assert_eq!(satisfaits[0].recette, "recadrer-le-marketing");
    // Le « parce que » est la phrase qu'on veut lire dans un journal.
    assert!(satisfaits[0].parce_que.contains("cible"), "{}", satisfaits[0].parce_que);
    db.close().await;
}

#[tokio::test]
async fn une_recette_devenue_prete_declenche() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db).await;
    declencheur_de(&db, "quand-prete", "recette-prete", "recadrer-le-marketing")
        .await
        .unwrap();

    assert!(declencheur::evaluer(&db, p).await.unwrap().is_empty());
    memoire::noter(&db, p, "cible", "\"x\"", "saisie").await.unwrap();
    assert_eq!(declencheur::evaluer(&db, p).await.unwrap().len(), 1);
    db.close().await;
}

/// Une condition **négative** : ce qui manque encore doit pouvoir réveiller
/// quelqu'un, sinon on ne détecte que les bonnes nouvelles.
#[tokio::test]
async fn une_condition_negative_se_declenche_par_absence() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db).await;
    declencheur_de(&db, "si-manque", "concept-inconnu", "cible")
        .await
        .unwrap();

    assert_eq!(declencheur::evaluer(&db, p).await.unwrap().len(), 1);
    memoire::noter(&db, p, "cible", "\"x\"", "saisie").await.unwrap();
    assert!(declencheur::evaluer(&db, p).await.unwrap().is_empty());
    db.close().await;
}

#[tokio::test]
async fn une_anomalie_consignee_peut_declencher() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db).await;
    declencheur_de(
        &db,
        "si-code-orphelin",
        "anomalie-presente",
        solo_core::anomalie::CODE_ORPHELIN,
    )
    .await
    .unwrap();

    assert!(declencheur::evaluer(&db, p).await.unwrap().is_empty());
    solo_core::anomalie::signaler(
        &db,
        p,
        solo_core::anomalie::CODE_ORPHELIN,
        "truc",
        "détail",
    )
    .await
    .unwrap();
    let satisfaits = declencheur::evaluer(&db, p).await.unwrap();
    assert_eq!(satisfaits.len(), 1);
    assert!(satisfaits[0].parce_que.contains("1 anomalie"));
    db.close().await;
}

/// Chaque projet a son propre état : un déclencheur satisfait chez l'un ne l'est
/// pas chez l'autre. C'est ce qui permet à une seule ligne de servir partout.
#[tokio::test]
async fn le_meme_declencheur_vaut_pour_chaque_projet_separement() {
    let db = base().await;
    let a = projet(&db).await;
    let b = projet(&db).await;
    terrain(&db).await;
    declencheur_de(&db, "si-cible", "concept-connu", "cible").await.unwrap();

    memoire::noter(&db, a, "cible", "\"x\"", "saisie").await.unwrap();
    assert_eq!(declencheur::evaluer(&db, a).await.unwrap().len(), 1);
    assert!(declencheur::evaluer(&db, b).await.unwrap().is_empty());
    db.close().await;
}

// ── Trois refus, trois silences évités ──────────────────────────────────────

#[tokio::test]
async fn une_condition_inconnue_est_refusee_avec_la_liste() {
    let db = base().await;
    terrain(&db).await;
    let erreur = declencheur_de(&db, "impossible", "quand-la-lune-est-pleine", "x")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("quand-la-lune-est-pleine"), "{erreur}");
    assert!(erreur.contains("recette-prete"), "les conditions doivent être listées");
    assert!(
        erreur.contains("ne se déclencherait jamais"),
        "le refus doit dire ce qu'on évite : {erreur}"
    );
    db.close().await;
}

#[tokio::test]
async fn un_declencheur_vers_une_recette_inconnue_est_refuse() {
    let db = base().await;
    terrain(&db).await;
    let erreur = declencheur::declarer(
        &db,
        &NouveauDeclencheur {
            code: "vers-le-vide".into(),
            libelle: None,
            condition: "concept-connu".into(),
            sujet: "cible".into(),
            recette: "jamais-declaree".into(),
        },
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(erreur.contains("jamais-declaree"), "{erreur}");
    assert!(erreur.contains("ne pourrait rien lancer"), "{erreur}");
    assert!(declencheur::lister(&db).await.unwrap().is_empty());
    db.close().await;
}

#[tokio::test]
async fn un_sujet_vide_est_refuse_en_rappelant_ce_qu_il_designe() {
    let db = base().await;
    terrain(&db).await;
    let erreur = declencheur_de(&db, "sans-sujet", "concept-connu", "   ")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("concept"), "{erreur}");
    db.close().await;
}

// ── Le point de contrôle du workflow ────────────────────────────────────────

/// *« L'orchestrateur mentionne-t-il un domaine ? Si oui, la consolidation a
/// échoué. »* Le mécanisme ne connaît ni marketing, ni documentation, ni CI : il
/// ne connaît que des conditions et des recettes.
#[tokio::test]
async fn le_mecanisme_ne_mentionne_aucun_domaine() {
    let manifeste = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(manifeste.join("src/declencheur.rs")).unwrap();
    // On lit le code seul : les commentaires ont le droit de citer l'exemple de
    // l'idéation (« le marketing recadre quand la cible bouge »), c'est même
    // ainsi qu'on retrouve d'où vient la règle.
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for domaine in ["marketing", "documentation", "personas", "\"ci\"", "conception"] {
        assert!(
            !code.contains(domaine),
            "le mécanisme mentionne le domaine {domaine} : la consolidation a échoué"
        );
    }
}

/// Le vocabulaire des conditions est **fermé**, comme celui des verbes — mais
/// pour une autre raison : là c'était la sécurité, ici c'est le silence.
#[tokio::test]
async fn le_vocabulaire_des_conditions_n_est_pas_en_base() {
    let db = base().await;
    for registre in ["condition", "conditions"] {
        assert!(solo_core::registre::codes(&db, registre)
            .await
            .unwrap()
            .is_empty());
    }
    assert!(declencheur::condition("recette-prete").is_some());
    assert!(declencheur::condition("inventee").is_none());
    db.close().await;
}

/// Évaluer **n'exécute rien** : agir suppose un observateur qui tourne, et c'est
/// une autre tâche. Constater séparément permet de regarder avant que quoi que
/// ce soit ne parte tout seul.
#[tokio::test]
async fn evaluer_n_execute_rien() {
    let db = base().await;
    let p = projet(&db).await;
    terrain(&db).await;
    declencheur_de(&db, "si-cible", "concept-connu", "cible").await.unwrap();
    memoire::noter(&db, p, "cible", "\"x\"", "saisie").await.unwrap();

    let avant = memoire::lister(&db, p).await.unwrap().len();
    declencheur::evaluer(&db, p).await.unwrap();
    assert_eq!(
        memoire::lister(&db, p).await.unwrap().len(),
        avant,
        "évaluer a produit un effet : ce n'est plus un constat"
    );
    // Le produit de la recette n'a pas été écrit.
    assert!(memoire::lire(&db, p, "message").await.unwrap().is_none());
    db.close().await;
}
