//! Test de session **S33** — phase D, tâche `archi-contexte-requete`.
//!
//! « Demander un contexte **déjà filtré** au lieu de tout charger puis trier à
//! l'affichage. La règle de sélection n'est plus redite dans chaque vue, et
//! l'interface cesse de faire le travail de la couche décision. »
//!
//! L'attendu du how-how : **« la règle de sélection n'est écrite qu'une fois »**.
//! C'est une propriété difficile à tester directement — on ne peut pas prouver
//! qu'une vue future ne la réécrira pas. Ce qui se teste, c'est ce qui la rend
//! inutile à réécrire : la sélection **a un nom**, et demander moins **coûte**
//! moins.
//!
//! Cette tâche était **due** : `archi-etats-restitution` (S31) en dépendait dans
//! le graphe et a été faite avant. Elle marchait ; elle chargeait tout.

use solo_core::concept::{self, NouveauConcept};
use solo_core::contexte::{self, Filtre};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, NouveauFournisseur};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::restitution::{ABSENT_NON_RESOLVABLE, ABSENT_RESOLVABLE, DERIVE, PRESENT_FRAIS};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s33_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Contexte".into(),
            chemin: format!("/tmp/s33-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

/// Le socle, plus un projet qui connaît une seule chose.
async fn terrain(db: &Db) -> i64 {
    solo_core::socle::amorcer(db).await.unwrap();
    let p = projet(db).await;
    memoire::noter(db, p, "chemin-projet", "\"C:/dev/solo\"", "scan")
        .await
        .unwrap();
    p
}

// ── Descendue dans la requête : demander moins coûte moins ──────────────────

/// **La propriété qui donne son sens à la tâche.** Le contexte d'une recette de
/// trois ingrédients évalue **trois** états, pas les onze du vocabulaire.
#[tokio::test]
async fn demander_le_contexte_d_une_recette_n_evalue_que_ses_ingredients() {
    let db = base().await;
    let p = terrain(&db).await;

    let tout = contexte::demander(&db, p, &Filtre::default()).await.unwrap();
    assert!(tout.evalues >= 11, "sans filtre, tout le vocabulaire est évalué");

    let cible = contexte::demander(
        &db,
        p,
        &Filtre::default().pour_recette("preparer-lancement"),
    )
    .await
    .unwrap();
    assert_eq!(cible.evalues, 3, "seuls les ingrédients de la recette");
    assert!(
        cible.evalues < tout.evalues,
        "demander moins doit coûter moins : {} contre {}",
        cible.evalues,
        tout.evalues
    );
    db.close().await;
}

/// Une borne s'applique **avant** de continuer à évaluer : demander deux lignes
/// ne doit pas coûter le calcul de onze états.
#[tokio::test]
async fn une_borne_arrete_l_evaluation_au_lieu_de_trier_apres() {
    let db = base().await;
    let p = terrain(&db).await;

    let borne = contexte::demander(&db, p, &Filtre::default().au_plus(2))
        .await
        .unwrap();
    assert_eq!(borne.elements.len(), 2);
    assert!(
        borne.evalues <= 3,
        "l'évaluation doit s'arrêter, pas trier après : {} évalués",
        borne.evalues
    );
    db.close().await;
}

// ── La sélection a un nom ───────────────────────────────────────────────────

#[tokio::test]
async fn a_faire_ne_rend_que_ce_sur_quoi_on_peut_agir() {
    let db = base().await;
    let p = terrain(&db).await;

    let a_faire = contexte::demander(&db, p, &Filtre::a_faire()).await.unwrap();
    assert!(!a_faire.elements.is_empty());
    for e in &a_faire.elements {
        assert_ne!(e.etat, PRESENT_FRAIS, "ce qui est su n'est pas à faire");
        assert_ne!(
            e.etat, ABSENT_NON_RESOLVABLE,
            "une impasse n'est pas actionnable : elle est bloquante"
        );
    }
    db.close().await;
}

#[tokio::test]
async fn acquis_ne_rend_que_ce_qui_est_su() {
    let db = base().await;
    let p = terrain(&db).await;
    memoire::noter(&db, p, "port-dev", "1420", "calcul").await.unwrap();

    let acquis = contexte::demander(&db, p, &Filtre::acquis()).await.unwrap();
    let etats: Vec<&str> = acquis.elements.iter().map(|e| e.etat.as_str()).collect();
    assert!(etats.iter().all(|e| *e == PRESENT_FRAIS || *e == DERIVE));
    // Donné par un scan et calculé : les deux sont acquis, pour deux raisons.
    assert_eq!(acquis.elements.len(), 2);
    db.close().await;
}

#[tokio::test]
async fn bloquant_ne_rend_que_les_impasses() {
    let db = base().await;
    let p = projet(&db).await;
    concept::declarer(
        &db,
        &NouveauConcept {
            code: "sans-voie".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    concept::declarer(
        &db,
        &NouveauConcept {
            code: "avec-voie".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    fournisseur::declarer(
        &db,
        &NouveauFournisseur {
            concept: "avec-voie".into(),
            genre: "calcul".into(),
            cible: None,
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

    let bloquant = contexte::demander(&db, p, &Filtre::bloquant()).await.unwrap();
    assert_eq!(bloquant.elements.len(), 1);
    assert_eq!(bloquant.elements[0].concept, "sans-voie");
    assert_eq!(bloquant.elements[0].etat, ABSENT_NON_RESOLVABLE);
    db.close().await;
}

/// Les quatre préréglages **partitionnent** les sept états : tout élément est
/// dans un et un seul. Sans ça, une vue devrait inventer un cinquième filtre —
/// et la règle serait réécrite ailleurs, ce que la tâche existe pour empêcher.
#[tokio::test]
async fn les_quatre_prereglages_partitionnent_les_sept_etats() {
    let db = base().await;
    let p = terrain(&db).await;
    memoire::noter(&db, p, "port-dev", "1420", "calcul").await.unwrap();

    let tout = contexte::demander(&db, p, &Filtre::default()).await.unwrap();
    let mut vus = 0;
    for filtre in [
        Filtre::a_faire(),
        Filtre::bloquant(),
        Filtre::acquis(),
        Filtre::en_attente(),
    ] {
        vus += contexte::demander(&db, p, &filtre).await.unwrap().elements.len();
    }
    assert_eq!(
        vus,
        tout.elements.len(),
        "les quatre préréglages doivent couvrir tout, sans recouvrement"
    );
    db.close().await;
}

// ── Le filtre vide reste une demande légitime ───────────────────────────────

#[tokio::test]
async fn sans_filtre_on_obtient_tout_et_c_est_explicite() {
    let db = base().await;
    let p = terrain(&db).await;

    let tout = contexte::demander(&db, p, &Filtre::default()).await.unwrap();
    assert_eq!(tout.elements.len(), tout.evalues, "rien n'a été écarté");
    db.close().await;
}

/// Combiner recette **et** état : c'est le cas réel — « ce qui manque à cette
/// recette-ci » — et il ne doit pas demander deux appels puis une intersection.
#[tokio::test]
async fn recette_et_etat_se_combinent_en_une_demande() {
    let db = base().await;
    let p = terrain(&db).await;

    let manques = contexte::demander(
        &db,
        p,
        &Filtre::a_faire().pour_recette("preparer-lancement"),
    )
    .await
    .unwrap();
    assert_eq!(manques.evalues, 3, "on n'évalue que les ingrédients");
    // `chemin-projet` est connu : il n'est pas à faire.
    assert!(manques.elements.iter().all(|e| e.concept != "chemin-projet"));
    assert!(manques
        .elements
        .iter()
        .all(|e| e.etat == ABSENT_RESOLVABLE || e.etat == solo_core::restitution::PRESENT_PERIME));
    db.close().await;
}
