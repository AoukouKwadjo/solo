//! Test de session **S47** — phase D, tâche `archi-reprise`.
//!
//! « Quand une recette composite échoue en cours de route, **conserver les
//! produits déjà obtenus**, les marquer comme acquis, et **signaler l'exécution
//! comme incomplète**. La reprise repart de l'étage manquant. **Ni tout jeter,
//! ni laisser croire à un succès.** »
//!
//! Trois interdits en une phrase, et un test chacun. Le plus intéressant est le
//! troisième : **la reprise ne demande aucun état**. Les produits obtenus sont
//! en mémoire, donc l'échelle recalculée ne remet pas les étages franchis — elle
//! repart d'elle-même de l'étage manquant.

use solo_agent::capacites::Capacites;
use solo_agent::execution::{self, Demande, ABOUTI, DEJA_ACQUIS, ECHOUE};
use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Etape, Ingredient, NouvelleRecette};
use solo_core::reprise;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s47_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Reprise".into(),
            chemin: format!("/tmp/s47-{n}"),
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
            classe: "court".into(),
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
        },
    )
    .await
    .unwrap();
}

fn note(concept: &str, valeur: &str) -> Etape {
    Etape {
        verbe: "noter-valeur".into(),
        arguments: serde_json::json!({ "concept": concept, "valeur": valeur }),
        ordre: 1,
    }
}

fn demande(projet_id: i64, code: &str) -> Demande {
    Demande {
        projet_id,
        code: code.into(),
        confirme: true,
    }
}

/// Une échelle à deux étages : `livrer` exige `paquet`, que `emballer` produit.
/// `emballer` exige `matiere`, qui se saisit.
async fn deux_etages(db: &Db) -> i64 {
    let p = projet(db).await;
    declarer(db, &["matiere", "paquet", "livraison"]).await;
    recette_de(db, "emballer", "paquet", &["matiere"], vec![note("paquet", "un carton")]).await;
    recette_de(db, "livrer", "livraison", &["paquet"], vec![note("livraison", "partie")]).await;
    p
}

// ── L'échelle ───────────────────────────────────────────────────────────────

/// Ce qu'il faut monter, dans l'ordre : les producteurs d'abord, la cible en
/// dernier. Un ingrédient déjà connu n'ajoute aucun barreau.
#[tokio::test]
async fn l_echelle_met_les_producteurs_avant_la_cible() {
    let db = base().await;
    let p = deux_etages(&db).await;

    let echelle = reprise::echelle(&db, p, "livrer").await.unwrap();
    let codes: Vec<&str> = echelle.iter().map(|b| b.recette.as_str()).collect();
    assert_eq!(codes, vec!["emballer", "livrer"], "on monte du bas vers le haut");
    assert_eq!(echelle[0].produit, "paquet");
    assert!(echelle[0].parce_que.contains("manque plus haut"), "{}", echelle[0].parce_que);
    assert!(echelle[1].parce_que.contains("visée"));

    // Le paquet connu : l'étage du bas disparaît de l'échelle.
    memoire::noter(&db, p, "paquet", "déjà là", "saisie").await.unwrap();
    let courte = reprise::echelle(&db, p, "livrer").await.unwrap();
    assert_eq!(courte.len(), 1);
    assert_eq!(courte[0].recette, "livrer");
    db.close().await;
}

// ── Ni tout jeter ───────────────────────────────────────────────────────────

/// **Le test de la session.** Deux étages, le second échoue (il lui manque un
/// verbe résoluble). Le produit du premier reste **acquis**, et rien ne le
/// défait.
#[tokio::test]
async fn un_echec_en_route_ne_jette_pas_ce_qui_est_acquis() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["matiere", "paquet", "adresse", "livraison"]).await;
    recette_de(&db, "emballer", "paquet", &["matiere"], vec![note("paquet", "un carton")]).await;
    // `livrer` exige `paquet` **et** `adresse` ; l'adresse n'est produite par
    // aucune recette, donc l'étage du haut ne sera pas prêt.
    recette_de(
        &db,
        "livrer",
        "livraison",
        &["paquet", "adresse"],
        vec![note("livraison", "partie")],
    )
    .await;
    memoire::noter(&db, p, "matiere", "du carton", "saisie").await.unwrap();

    let rapport = execution::executer_compose(&db, &Capacites::machine(), &demande(p, "livrer"))
        .await
        .unwrap();

    assert!(!rapport.complete, "on ne laisse pas croire à un succès");
    assert_eq!(rapport.etage_manquant.as_deref(), Some("livrer"));
    assert_eq!(rapport.etages[0].statut, ABOUTI);
    assert_eq!(rapport.etages[1].statut, ECHOUE);
    assert_eq!(rapport.acquis, vec!["paquet".to_string()]);

    // **Ni tout jeter** : le produit du premier étage est toujours en mémoire.
    assert!(
        memoire::lire(&db, p, "paquet").await.unwrap().is_some(),
        "aucune transaction n'enveloppe la montée — ce serait « tout jeter »"
    );
    // Et le sommet, lui, n'a rien écrit.
    assert!(memoire::lire(&db, p, "livraison").await.unwrap().is_none());
    db.close().await;
}

// ── Ni laisser croire à un succès ───────────────────────────────────────────

/// Le compte rendu **survit à la fenêtre** : une ligne dans `execution`, avec
/// l'étage manquant nommé. Un compte rendu qui disparaît laisse croire.
#[tokio::test]
async fn une_execution_incomplete_est_signalee_et_persiste() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["matiere", "paquet", "adresse", "livraison"]).await;
    recette_de(&db, "emballer", "paquet", &["matiere"], vec![note("paquet", "un carton")]).await;
    recette_de(
        &db,
        "livrer",
        "livraison",
        &["paquet", "adresse"],
        vec![note("livraison", "partie")],
    )
    .await;
    memoire::noter(&db, p, "matiere", "du carton", "saisie").await.unwrap();

    execution::executer_compose(&db, &Capacites::machine(), &demande(p, "livrer"))
        .await
        .unwrap();

    let incompletes = reprise::incompletes(&db, Some(p)).await.unwrap();
    assert_eq!(incompletes.len(), 1);
    let e = &incompletes[0];
    assert!(!e.complete());
    assert_eq!(e.recette, "livrer");
    assert_eq!(e.etage_manquant.as_deref(), Some("livrer"));
    assert_eq!(e.acquis(), vec!["paquet".to_string()]);
    assert!(e.parce_que.contains("reste acquis"), "{}", e.parce_que);
    db.close().await;
}

/// On **ajoute** une ligne par tentative, on ne remplace pas : savoir qu'une
/// composition a échoué trois fois au même étage vaut plus que de savoir qu'elle
/// a échoué la dernière fois.
#[tokio::test]
async fn chaque_tentative_laisse_sa_propre_trace() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["matiere", "paquet", "adresse", "livraison"]).await;
    recette_de(&db, "emballer", "paquet", &["matiere"], vec![note("paquet", "un carton")]).await;
    recette_de(
        &db,
        "livrer",
        "livraison",
        &["paquet", "adresse"],
        vec![note("livraison", "partie")],
    )
    .await;
    memoire::noter(&db, p, "matiere", "du carton", "saisie").await.unwrap();

    for _ in 0..3 {
        execution::executer_compose(&db, &Capacites::machine(), &demande(p, "livrer"))
            .await
            .unwrap();
    }
    assert_eq!(reprise::historique(&db, p, Some("livrer")).await.unwrap().len(), 3);
    db.close().await;
}

// ── La reprise repart de l'étage manquant ───────────────────────────────────

/// **La propriété centrale : la reprise ne demande aucun état.** Après un échec,
/// on lève l'obstacle et on relance — l'étage déjà franchi est reconnu comme
/// acquis, pas refait, et la montée reprend au bon endroit.
#[tokio::test]
async fn la_reprise_repart_de_l_etage_manquant_sans_aucun_etat() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["matiere", "paquet", "adresse", "livraison"]).await;
    recette_de(&db, "emballer", "paquet", &["matiere"], vec![note("paquet", "un carton")]).await;
    recette_de(
        &db,
        "livrer",
        "livraison",
        &["paquet", "adresse"],
        vec![note("livraison", "partie")],
    )
    .await;
    memoire::noter(&db, p, "matiere", "du carton", "saisie").await.unwrap();

    let premier = execution::executer_compose(&db, &Capacites::machine(), &demande(p, "livrer"))
        .await
        .unwrap();
    assert!(!premier.complete);

    // L'obstacle est levé — quelqu'un a répondu à la question qui manquait.
    memoire::noter(&db, p, "adresse", "12 rue du test", "saisie").await.unwrap();

    // On relance **sans rien lui dire** de la tentative précédente.
    let second = execution::executer_compose(&db, &Capacites::machine(), &demande(p, "livrer"))
        .await
        .unwrap();

    assert!(second.complete, "cette fois le sommet est atteint");
    assert_eq!(second.etage_manquant, None);
    // L'étage franchi n'est pas refait : il est reconnu comme acquis.
    let emballer = second.etages.iter().find(|e| e.recette == "emballer");
    assert!(
        emballer.is_none() || emballer.unwrap().statut == DEJA_ACQUIS,
        "l'étage franchi ne se repaie pas : {:?}",
        second.etages
    );
    assert!(memoire::lire(&db, p, "livraison").await.unwrap().is_some());
    db.close().await;
}

/// Une composition qui passe du premier coup est **complète**, et rien de
/// contraire n'est signalé.
#[tokio::test]
async fn une_montee_sans_obstacle_est_complete() {
    let db = base().await;
    let p = deux_etages(&db).await;
    memoire::noter(&db, p, "matiere", "du carton", "saisie").await.unwrap();

    let rapport = execution::executer_compose(&db, &Capacites::machine(), &demande(p, "livrer"))
        .await
        .unwrap();
    assert!(rapport.complete);
    assert_eq!(rapport.etage_manquant, None);
    assert_eq!(rapport.acquis, vec!["paquet".to_string(), "livraison".to_string()]);
    assert!(reprise::incompletes(&db, Some(p)).await.unwrap().is_empty());
    db.close().await;
}

/// Le compte rendu d'une tentative **ne voyage pas** (S41) : ce qui a été obtenu
/// voyage déjà par la mémoire, et l'échec d'une machine ne dit rien de ce
/// qu'une autre saurait faire.
#[test]
fn le_compte_rendu_d_execution_ne_voyage_pas() {
    assert_eq!(
        solo_core::extraction::nature("execution"),
        Some(solo_core::extraction::Nature::Derive)
    );
    assert!(!solo_core::extraction::perimetre().contains(&"execution"));
}
