//! Test de session **S69** — idéation `intrafassage`, tâche
//! `intra-socle-presentation`.
//!
//! « Un projet neuf doit avoir un écran utilisable **sans que personne n'ait
//! rien déclaré**. »
//!
//! Le moment décisif du thème : un projet neuf dont le premier écran est
//! utilisable.

use solo_core::db::{self, Db};
use solo_core::groupe::{self, NouveauGroupe};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::socle_presentation;
use solo_core::squelette;
use solo_core::vue::Moment;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s69_db_{}_{n}_{}",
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
            nom: "Neuf".into(),
            chemin: format!("/tmp/s69p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

/// **Le moment décisif** : un projet neuf, rien de déclaré, un écran utilisable.
#[tokio::test]
async fn un_projet_neuf_a_un_ecran_utilisable_sans_rien_declarer() {
    let db = base().await;
    socle_presentation::amorcer(&db).await.unwrap();
    let p = projet(&db).await;

    let s = squelette::assembler(&db, p, Moment::CoupDOeil, &[]).await.unwrap();

    assert!(!s.modules.is_empty(), "un projet neuf doit avoir des modules");
    assert_eq!(s.profondeur(), 3, "les trois niveaux sont peuplés");
    assert!(
        !s.sujets_atteignables().is_empty(),
        "et il y a quelque chose à montrer"
    );

    // Chaque module admis répond à sa question d'admission.
    for module in &s.modules {
        assert!(
            !module.probleme.trim().is_empty(),
            "le module « {} » doit dire quel problème il règle",
            module.code
        );
        assert!(!module.pages.is_empty(), "un module rendu a des pages");
    }
}

/// **Idempotent** : rejouer le socle ne duplique rien.
///
/// C'est la propriété qui permet de l'appliquer à chaque démarrage sans avoir à
/// savoir si c'est le premier — exactement la politique de S23.
#[tokio::test]
async fn rejouer_le_socle_ne_duplique_rien() {
    let db = base().await;
    let premier = socle_presentation::amorcer(&db).await.unwrap();
    let p = projet(&db).await;
    let avant = squelette::assembler(&db, p, Moment::CoupDOeil, &[]).await.unwrap();

    for _ in 0..3 {
        let rejoue = socle_presentation::amorcer(&db).await.unwrap();
        assert_eq!(rejoue, premier, "le socle pose toujours la même chose");
    }

    let apres = squelette::assembler(&db, p, Moment::CoupDOeil, &[]).await.unwrap();
    assert_eq!(apres.modules.len(), avant.modules.len());
    assert_eq!(apres.sujets_atteignables(), avant.sujets_atteignables());
}

/// **Le repli sur le groupe du socle**, et le fait qu'un vrai groupe le masque.
///
/// Ce n'est pas un cas particulier caché : c'est la cascade connue avec un étage
/// de plus.
#[tokio::test]
async fn un_vrai_groupe_masque_celui_du_socle() {
    let db = base().await;
    socle_presentation::amorcer(&db).await.unwrap();
    let p = projet(&db).await;

    // Sans groupe : le socle s'applique.
    let du_socle = squelette::assembler(&db, p, Moment::CoupDOeil, &[]).await.unwrap();
    assert!(!du_socle.modules.is_empty());

    // Avec un groupe qui n'organise rien : plus aucun module.
    groupe::declarer(
        &db,
        &NouveauGroupe {
            code: "minimal".into(),
            nom: "Minimal".into(),
            ressemblance: "des projets qui n'ont besoin de rien".into(),
            ordre: 0,
        },
    )
    .await
    .unwrap();
    groupe::rattacher(&db, "minimal", p).await.unwrap();

    let du_groupe = squelette::assembler(&db, p, Moment::CoupDOeil, &[]).await.unwrap();
    assert!(
        du_groupe.modules.is_empty(),
        "un projet rattaché à un vrai groupe ne voit jamais celui du socle"
    );
}

/// Le socle **ne décrit aucun projet particulier**.
///
/// Tout y est déclaré au niveau socle (`projet_id = NULL`), ce qui permet à une
/// surcharge de projet de le masquer — et non l'inverse.
#[tokio::test]
async fn le_socle_ne_decrit_aucun_projet_particulier() {
    let db = base().await;
    socle_presentation::amorcer(&db).await.unwrap();

    let attaches: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM vue WHERE projet_id IS NOT NULL")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(attaches, 0, "aucune vue du socle n'appartient à un projet");

    for table in ["page_declaree", "page_composant"] {
        let n: i64 = sqlx::query_scalar(&format!(
            "SELECT COUNT(*) FROM {table} WHERE projet_id IS NOT NULL"
        ))
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(n, 0, "{table} : le socle ne vise aucun projet");
    }
}

/// Deux projets neufs voient **le même** écran — le socle est le même pour tous.
#[tokio::test]
async fn deux_projets_neufs_voient_le_meme_ecran() {
    let db = base().await;
    socle_presentation::amorcer(&db).await.unwrap();
    let a = projet(&db).await;
    let b = projet(&db).await;

    let sa = squelette::assembler(&db, a, Moment::CoupDOeil, &[]).await.unwrap();
    let sb = squelette::assembler(&db, b, Moment::CoupDOeil, &[]).await.unwrap();

    assert_eq!(sa.sujets_atteignables(), sb.sujets_atteignables());
    let modules = |s: &solo_core::squelette::Squelette| -> Vec<String> {
        s.modules.iter().map(|m| m.code.clone()).collect()
    };
    assert_eq!(modules(&sa), modules(&sb));
}

/// **Le socle passe tous les refus** qu'il a lui-même contribué à poser.
///
/// C'est la vraie valeur de ce test : le socle est le premier vrai client de la
/// couche. S'il devait contourner une garde pour s'appliquer, la garde serait
/// mauvaise.
#[tokio::test]
async fn le_socle_passe_tous_les_refus() {
    let db = base().await;
    // Si un module n'avait pas de problème, une synthèse pas de source, un sujet
    // un genre non déclaré, un composant une distance excessive — `amorcer`
    // échouerait ici. Aucun `expect` complaisant : on veut l'erreur telle quelle.
    let pose = socle_presentation::amorcer(&db).await.unwrap();

    assert!(pose.modules >= 4);
    assert!(pose.sujets >= 9);
    assert!(pose.vues >= 12);
    assert!(pose.pages >= 7);
    assert!(pose.composants >= 9);

    // Et rien n'est hors de portée.
    let p = projet(&db).await;
    assert!(solo_core::distance::hors_portee(&db, p).await.unwrap().is_empty());
}

/// La carte du projet fonctionne sur un projet neuf.
#[tokio::test]
async fn la_carte_fonctionne_des_le_premier_ecran() {
    let db = base().await;
    socle_presentation::amorcer(&db).await.unwrap();
    let p = projet(&db).await;

    let c = solo_core::carte::du_projet(&db, p, Moment::CoupDOeil, &[]).await.unwrap();
    assert!(!c.noeuds.is_empty());
    assert!(c.hors_portee.is_empty());
    assert!(
        c.orphelins.is_empty(),
        "le socle range tous les sujets qu'il déclare : {:?}",
        c.orphelins
    );
}
