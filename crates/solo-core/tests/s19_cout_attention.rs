//! Test de session **S19** — phase D, tâche d'idéation `archi-cout-attention`.
//!
//! « Deux grandeurs distinctes, jamais additionnées, dont la priorité relative
//! **s'inverse selon le moment** : au repos une question est souvent préférable,
//! en pleine exécution le calcul devient moins cher puisqu'il ne coûte aucune
//! interruption. »
//!
//! L'attendu du workflow tient en six mots : **« l'ordre s'inverse selon le
//! moment »**. Un seul test le prouve — les mêmes deux voies, les mêmes coûts,
//! deux ordres. Tout le reste de ce fichier protège cette propriété.
//!
//! Pourquoi ça compte : sans cette inversion, le moteur préfère toujours
//! interrompre plutôt que calculer, et l'outil devient épuisant **sans qu'aucun
//! test fonctionnel ne le signale**. C'est une erreur de modèle, pas un bug.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, Moment, NouveauFournisseur};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s19_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

/// Un projet : depuis `archi-portee-cascade`, une voie se lit **depuis** un
/// projet (le socle et la surcharge locale sont réunis).
async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Moment".into(),
            chemin: format!("/tmp/s19p-{n}"),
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

/// Deux voies dont la question est **la moins chère au total** (1 contre 2) :
/// elle gagne au repos, elle perd en exécution. Le total, lui, n'a pas bougé.
async fn deux_voies(db: &Db) {
    declarer(db, "port-dev").await;
    voie(db, "port-dev", "question", 0, 1).await;
    voie(db, "port-dev", "calcul", 2, 0).await;
}

// ── L'inversion ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn l_ordre_s_inverse_selon_le_moment() {
    let db = base().await;
    let p = projet(&db).await;
    deux_voies(&db).await;

    let au_repos = fournisseur::pour(&db, p, "port-dev", Moment::Repos).await.unwrap();
    let en_cours = fournisseur::pour(&db, p, "port-dev", Moment::Execution)
        .await
        .unwrap();

    // Au repos, on épargne la machine : demander est le moins coûteux.
    assert_eq!(au_repos[0].genre, "question");
    // En exécution, on épargne l'attention : calculer devient préférable.
    assert_eq!(en_cours[0].genre, "calcul");

    // Mêmes voies, mêmes coûts : seul le moment a changé.
    assert_eq!(au_repos.len(), en_cours.len());
    assert_eq!(
        au_repos[0].cout_machine + au_repos[0].cout_attention,
        1,
        "la question reste la moins chère au total, et perd quand même"
    );
    db.close().await;
}

/// Le moment n'invente rien : quand une voie domine sur **les deux**
/// dimensions, elle gagne dans les deux moments.
#[tokio::test]
async fn une_voie_meilleure_partout_gagne_quel_que_soit_le_moment() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, "port-dev").await;
    voie(&db, "port-dev", "magasin", 0, 0).await;
    voie(&db, "port-dev", "question", 2, 2).await;

    for moment in [Moment::Repos, Moment::Execution] {
        assert_eq!(
            fournisseur::pour(&db, p, "port-dev", moment).await.unwrap()[0].genre,
            "magasin",
            "à {moment:?}"
        );
    }
    db.close().await;
}

/// À moment fixé, l'ordre reste **reproductible** : c'est ce qui distingue une
/// priorité qui dépend du contexte d'une priorité qui dépend du hasard.
#[tokio::test]
async fn a_moment_fixe_l_ordre_ne_bouge_pas() {
    let db = base().await;
    let p = projet(&db).await;
    deux_voies(&db).await;

    for moment in [Moment::Repos, Moment::Execution] {
        let reference = fournisseur::pour(&db, p, "port-dev", moment).await.unwrap();
        for _ in 0..5 {
            assert_eq!(
                fournisseur::pour(&db, p, "port-dev", moment).await.unwrap(),
                reference
            );
        }
    }
    db.close().await;
}

/// Le défaut est le **repos** : rien n'est en cours tant que personne ne l'a
/// dit. Supposer l'inverse ferait éviter les questions en permanence, ce qui est
/// le comportement épuisant qu'on cherche justement à empêcher — dans l'autre
/// sens.
#[tokio::test]
async fn le_defaut_est_le_repos() {
    assert_eq!(Moment::default(), Moment::Repos);
}

// ── L'inversion traverse le plan ────────────────────────────────────────────

#[tokio::test]
async fn le_plan_d_une_recette_suit_le_moment() {
    let db = base().await;
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let p = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Moment".into(),
            chemin: format!("/tmp/s19-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;

    deux_voies(&db).await;
    declarer(&db, "script-lancement").await;
    recette::declarer(
        &db,
        &NouvelleRecette {
            code: "preparer-lancement".into(),
            libelle: None,
            description: None,
            produit: "script-lancement".into(),
            ingredients: vec![Ingredient {
                concept: "port-dev".into(),
                requis: true,
                ordre: 0,
            }],
            etapes: vec![],
            classe: "court".into(),
        },
    )
    .await
    .unwrap();

    let repos = fournisseur::plan(&db, p, "preparer-lancement", Moment::Repos)
        .await
        .unwrap();
    let execution = fournisseur::plan(&db, p, "preparer-lancement", Moment::Execution)
        .await
        .unwrap();

    assert_eq!(repos.pistes[0].voies[0].genre, "question");
    assert_eq!(execution.pistes[0].voies[0].genre, "calcul");
    // Ce qui manque ne dépend pas du moment — seule la voie proposée change.
    assert_eq!(repos.pistes[0].concept, execution.pistes[0].concept);
    assert_eq!(repos.impasses, execution.impasses);
    db.close().await;
}
