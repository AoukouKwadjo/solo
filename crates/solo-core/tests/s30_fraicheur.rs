//! Test de session **S30** — phase D, tâche d'idéation `archi-fraicheur`.
//!
//! « Faire déclarer à chaque concept sa propre durée de validité, et la faire
//! respecter par l'arbitrage : un ingrédient présent en mémoire mais **périmé
//! est traité exactement comme absent**. Deux raffinements déterministes — la
//! validité peut être **relative** à d'autres éléments plutôt qu'à une durée, et
//! la péremption est **présentée plutôt que subie**. »
//!
//! L'attendu du workflow : *« une valeur périmée est refusée → le circuit des
//! fournisseurs se relance »*. C'est un défaut invisible : tout marche, les
//! recettes sont prêtes, et une valeur écrite il y a six mois pilote des
//! décisions d'aujourd'hui.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fraicheur::{self, NouvelleValidite};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s30_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Fraîcheur".into(),
            chemin: format!("/tmp/s30-{n}"),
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

/// Vieillit artificiellement une valeur, sans attendre.
async fn vieillir(db: &Db, projet_id: i64, concept: &str, secondes: i64) {
    sqlx::query(
        "UPDATE memoire SET maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now', ? || ' seconds') \
         WHERE projet_id = ? AND concept = ?",
    )
    .bind(format!("-{secondes}"))
    .bind(projet_id)
    .bind(concept)
    .execute(db)
    .await
    .unwrap();
}

async fn recette_exigeant(db: &Db, code: &str, exige: &[&str]) {
    recette::declarer(
        db,
        &NouvelleRecette {
            code: code.into(),
            libelle: None,
            description: None,
            produit: "produit".into(),
            ingredients: exige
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
}

// ── Périmé = absent, exactement ─────────────────────────────────────────────

/// **Le cœur de la tâche.** Une valeur est là, la recette est prête ; la valeur
/// vieillit, la recette cesse de l'être — sans que rien n'ait été effacé.
#[tokio::test]
async fn une_valeur_perimee_est_traitee_exactement_comme_absente() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["etat-git", "produit"]).await;
    recette_exigeant(&db, "situer", &["etat-git"]).await;
    fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "etat-git".into(),
            duree_secondes: Some(60),
            relative_a: None,
        },
    )
    .await
    .unwrap();

    memoire::noter(&db, p, "etat-git", "\"propre\"", "calcul").await.unwrap();
    let etat = recette::etat(&db, p, "situer").await.unwrap();
    assert!(etat.prete, "fraîche, la valeur compte");
    assert!(etat.perimes.is_empty());

    // Deux minutes plus tard.
    vieillir(&db, p, "etat-git", 120).await;
    let etat = recette::etat(&db, p, "situer").await.unwrap();
    assert!(!etat.prete, "périmée, elle ne compte plus");
    assert_eq!(etat.manquants, vec!["etat-git"]);
    assert!(etat.presents.is_empty());
    db.close().await;
}

/// Sans règle déclarée, **rien ne périme** : la fraîcheur ne s'invite pas.
#[tokio::test]
async fn sans_regle_une_valeur_ne_perime_jamais() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["stable", "produit"]).await;
    recette_exigeant(&db, "utiliser", &["stable"]).await;
    memoire::noter(&db, p, "stable", "\"x\"", "saisie").await.unwrap();
    vieillir(&db, p, "stable", 60 * 60 * 24 * 365).await;

    assert!(recette::etat(&db, p, "utiliser").await.unwrap().prete);
    assert!(fraicheur::perimes(&db, p).await.unwrap().is_empty());
    db.close().await;
}

// ── Présentée, pas subie ────────────────────────────────────────────────────

/// La valeur périmée **reste en mémoire** et la raison est donnée. Sans ça, un
/// ingrédient passerait de « présent » à « manquant » sans explication, et on
/// chercherait longtemps.
#[tokio::test]
async fn la_peremption_est_presentee_et_la_valeur_conservee() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["etat-git", "produit"]).await;
    recette_exigeant(&db, "situer", &["etat-git"]).await;
    fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "etat-git".into(),
            duree_secondes: Some(60),
            relative_a: None,
        },
    )
    .await
    .unwrap();
    memoire::noter(&db, p, "etat-git", "\"propre\"", "calcul").await.unwrap();
    vieillir(&db, p, "etat-git", 120).await;

    // Présentée : l'état de la recette le dit.
    let etat = recette::etat(&db, p, "situer").await.unwrap();
    assert_eq!(etat.perimes, vec!["etat-git"]);

    // Et la raison est lisible.
    let perimes = fraicheur::perimes(&db, p).await.unwrap();
    assert_eq!(perimes.len(), 1);
    assert!(perimes[0].parce_que.contains("60 seconde"), "{}", perimes[0].parce_que);

    // Pas subie : rien n'a été effacé ni recalculé — on peut encore montrer
    // l'ancienne valeur à côté de l'avertissement.
    assert_eq!(
        memoire::lire(&db, p, "etat-git").await.unwrap().as_deref(),
        Some("\"propre\"")
    );
    db.close().await;
}

// ── Validité relative ───────────────────────────────────────────────────────

/// Le raffinement qui manquait : un script de lancement périme quand la commande
/// de lancement change. **Aucune durée n'aurait su le dire.**
#[tokio::test]
async fn une_valeur_perime_quand_ce_dont_elle_depend_change() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["commande-lancement", "script-lancement", "produit"]).await;
    recette_exigeant(&db, "lancer", &["script-lancement"]).await;
    fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "script-lancement".into(),
            duree_secondes: None,
            relative_a: Some("commande-lancement".into()),
        },
    )
    .await
    .unwrap();

    memoire::noter(&db, p, "commande-lancement", "\"npm run dev\"", "saisie")
        .await
        .unwrap();
    // Le script est calculé **après** la commande : il est frais.
    memoire::noter(&db, p, "script-lancement", "\"cd . && npm run dev\"", "recette")
        .await
        .unwrap();
    assert!(recette::etat(&db, p, "lancer").await.unwrap().prete);

    // La commande change → le script périme, sans qu'aucune durée n'intervienne.
    memoire::noter(&db, p, "commande-lancement", "\"npm run tauri dev\"", "saisie")
        .await
        .unwrap();
    let etat = recette::etat(&db, p, "lancer").await.unwrap();
    assert!(!etat.prete);
    assert_eq!(etat.perimes, vec!["script-lancement"]);
    let perimes = fraicheur::perimes(&db, p).await.unwrap();
    assert!(
        perimes[0].parce_que.contains("commande-lancement"),
        "{}",
        perimes[0].parce_que
    );
    db.close().await;
}

/// Refaire le calcul rend la fraîcheur : le circuit des fournisseurs s'est
/// relancé, et la valeur redevient valable.
#[tokio::test]
async fn recalculer_rend_la_fraicheur() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["source", "derive", "produit"]).await;
    recette_exigeant(&db, "utiliser", &["derive"]).await;
    fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "derive".into(),
            duree_secondes: None,
            relative_a: Some("source".into()),
        },
    )
    .await
    .unwrap();

    memoire::noter(&db, p, "derive", "\"vieux\"", "recette").await.unwrap();
    memoire::noter(&db, p, "source", "\"neuf\"", "saisie").await.unwrap();
    assert!(!recette::etat(&db, p, "utiliser").await.unwrap().prete);

    memoire::noter(&db, p, "derive", "\"refait\"", "recette").await.unwrap();
    assert!(recette::etat(&db, p, "utiliser").await.unwrap().prete);
    assert!(fraicheur::perimes(&db, p).await.unwrap().is_empty());
    db.close().await;
}

// ── Refus à l'écriture ──────────────────────────────────────────────────────

#[tokio::test]
async fn une_regle_qui_ne_dit_rien_est_refusee() {
    let db = base().await;
    declarer(&db, &["a"]).await;
    let erreur = fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "a".into(),
            duree_secondes: None,
            relative_a: None,
        },
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(erreur.contains("ne dit rien"), "{erreur}");
    db.close().await;
}

#[tokio::test]
async fn une_duree_nulle_ou_negative_est_refusee() {
    let db = base().await;
    declarer(&db, &["a"]).await;
    let erreur = fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "a".into(),
            duree_secondes: Some(0),
            relative_a: None,
        },
    )
    .await
    .unwrap_err()
    .to_string();
    // Une valeur qui périme immédiatement n'est pas une valeur.
    assert!(erreur.contains("à chaque fois"), "{erreur}");
    db.close().await;
}

#[tokio::test]
async fn une_validite_qui_vise_un_concept_inconnu_est_refusee() {
    let db = base().await;
    declarer(&db, &["a"]).await;
    assert!(fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "a".into(),
            duree_secondes: None,
            relative_a: Some("jamais-declare".into()),
        }
    )
    .await
    .is_err());
    // …et un concept ne périme pas par rapport à lui-même.
    assert!(fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "a".into(),
            duree_secondes: None,
            relative_a: Some("a".into()),
        }
    )
    .await
    .is_err());
    db.close().await;
}

/// Retirer la règle rend la valeur éternelle : la fraîcheur se déclare et se
/// retire, comme tout le reste de la couche déclarative.
#[tokio::test]
async fn retirer_la_regle_arrete_la_peremption() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["a"]).await;
    fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "a".into(),
            duree_secondes: Some(10),
            relative_a: None,
        },
    )
    .await
    .unwrap();
    memoire::noter(&db, p, "a", "\"x\"", "saisie").await.unwrap();
    vieillir(&db, p, "a", 60).await;
    assert_eq!(fraicheur::perimes(&db, p).await.unwrap().len(), 1);

    fraicheur::retirer(&db, "a").await.unwrap();
    assert!(fraicheur::perimes(&db, p).await.unwrap().is_empty());
    db.close().await;
}

/// La péremption est **par projet** : la valeur d'un projet peut être fraîche et
/// celle d'un autre périmée, avec la même règle.
#[tokio::test]
async fn la_peremption_se_constate_projet_par_projet() {
    let db = base().await;
    let a = projet(&db).await;
    let b = projet(&db).await;
    declarer(&db, &["mesure"]).await;
    fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "mesure".into(),
            duree_secondes: Some(60),
            relative_a: None,
        },
    )
    .await
    .unwrap();
    memoire::noter(&db, a, "mesure", "\"1\"", "calcul").await.unwrap();
    memoire::noter(&db, b, "mesure", "\"2\"", "calcul").await.unwrap();
    vieillir(&db, a, "mesure", 120).await;

    assert_eq!(fraicheur::perimes(&db, a).await.unwrap().len(), 1);
    assert!(fraicheur::perimes(&db, b).await.unwrap().is_empty());
    db.close().await;
}
