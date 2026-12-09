//! Test de session **S58** — idéation `intrafassage`, tâche
//! `intra-sujet-vocabulaire`.
//!
//! « Nommer, dans un vocabulaire contrôlé, **ce qu'il y a à montrer**. […] Le
//! branchement de quarante cas est le symptôme de ce manque, pas la maladie. »
//!
//! Deux vocabulaires, deux politiques — c'est S15 rejoué sur la présentation :
//! le **genre** est ouvert au registre, le **sujet** est déclaré et refusé s'il
//! est inconnu.

use solo_core::db::{self, Db};
use solo_core::registre::{self, NouvelleEntree};
use solo_core::sujet::{self, NouveauSujet, REGISTRE_GENRE};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s58_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn genre(db: &Db, code: &str) {
    registre::definir(
        db,
        &NouvelleEntree {
            registre: REGISTRE_GENRE.into(),
            code: code.into(),
            libelle: Some(code.into()),
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
}

fn nouveau(genre: &str, code: &str, libelle: &str) -> NouveauSujet {
    NouveauSujet {
        genre: genre.into(),
        code: code.into(),
        libelle: libelle.into(),
        description: String::new(),
    }
}

/// Le genre est **ouvert** : on en invente un en base, sans recompiler.
///
/// C'est la moitié de la tâche, et c'est la politique du registre (S8) : « un
/// nouveau genre de sujet est de la donnée, pas du code relu ».
#[tokio::test]
async fn un_genre_s_invente_en_base() {
    let db = base().await;
    genre(&db, "valeur-de-concept").await;
    sujet::declarer(
        &db,
        &nouveau("valeur-de-concept", "gestionnaire-paquets", "Gestionnaire de paquets"),
    )
    .await
    .unwrap();

    // Un genre que personne n'avait prévu, ajouté sans toucher au binaire.
    genre(&db, "sante-du-depot").await;
    let s = sujet::declarer(
        &db,
        &nouveau("sante-du-depot", "branches-en-retard", "Branches en retard"),
    )
    .await
    .unwrap();
    assert_eq!(s.genre, "sante-du-depot");
    assert_eq!(sujet::lister(&db, None).await.unwrap().len(), 2);
}

/// Un genre absent du registre est refusé, et le refus **nomme les genres
/// connus**.
///
/// La politique de S15 : quand on se trompe de terme, la liste des termes
/// valides est exactement ce qu'on cherche.
#[tokio::test]
async fn un_genre_inconnu_est_refuse_avec_la_liste() {
    let db = base().await;
    genre(&db, "valeur-de-concept").await;
    genre(&db, "etat-de-recette").await;

    let message = sujet::declarer(&db, &nouveau("valuer-de-concept", "x", "X"))
        .await
        .unwrap_err()
        .to_string();

    assert!(message.contains("genre de sujet inconnu"));
    assert!(
        message.contains("valeur-de-concept") && message.contains("etat-de-recette"),
        "le refus doit nommer tous les genres connus : {message}"
    );
    assert!(
        sujet::lister(&db, None).await.unwrap().is_empty(),
        "un sujet refusé ne laisse rien derrière lui"
    );
}

/// **Le test qui justifie la table.** Un sujet inconnu est refusé, avec la
/// raison qui compte : une vue qui le désignerait ne montrerait rien, **sans
/// erreur**.
///
/// C'est la leçon de S10 : 67 liens réels disparaissaient sans trace parce
/// qu'un code orphelin ne provoquait rien.
#[tokio::test]
async fn un_sujet_inconnu_est_refuse_avant_qu_une_vue_le_designe() {
    let db = base().await;
    genre(&db, "valeur-de-concept").await;
    sujet::declarer(&db, &nouveau("valeur-de-concept", "stack", "Stack technique"))
        .await
        .unwrap();

    let message = sujet::exiger(&db, "stak").await.unwrap_err().to_string();
    assert!(message.contains("sujet inconnu"));
    assert!(
        message.contains("stack"),
        "le refus doit montrer ce qui existe : {message}"
    );
    assert!(
        message.contains("sans erreur"),
        "le refus doit dire *pourquoi* il refuse — sinon il passe pour de la rigidité : {message}"
    );

    assert_eq!(sujet::exiger(&db, "stack").await.unwrap().code, "stack");
}

/// Le code est unique **dans tout le vocabulaire**, pas par genre.
///
/// Une vue désigne son sujet par le code seul, sans dire de quel genre il est.
/// Deux homonymes de genres différents rendraient cette désignation ambiguë —
/// et l'ambiguïté se découvrirait à l'affichage, au pire moment.
#[tokio::test]
async fn deux_genres_ne_peuvent_pas_partager_un_code() {
    let db = base().await;
    genre(&db, "valeur-de-concept").await;
    genre(&db, "type-element").await;

    sujet::declarer(&db, &nouveau("valeur-de-concept", "stack", "Stack (valeur)"))
        .await
        .unwrap();
    // Même code, autre genre : c'est une **correction**, pas un second sujet.
    let s = sujet::declarer(&db, &nouveau("type-element", "stack", "Stack (éléments)"))
        .await
        .unwrap();

    assert_eq!(sujet::lister(&db, None).await.unwrap().len(), 1);
    assert_eq!(s.genre, "type-element");
    assert_eq!(s.libelle, "Stack (éléments)");
}

/// Lister par genre sert le seul usage qui en a besoin : montrer le vocabulaire
/// à qui déclare une vue.
#[tokio::test]
async fn le_vocabulaire_se_lit_par_genre() {
    let db = base().await;
    genre(&db, "valeur-de-concept").await;
    genre(&db, "etat-de-recette").await;
    sujet::declarer(&db, &nouveau("valeur-de-concept", "stack", "Stack")).await.unwrap();
    sujet::declarer(&db, &nouveau("valeur-de-concept", "base", "Base")).await.unwrap();
    sujet::declarer(&db, &nouveau("etat-de-recette", "deploiement", "Déploiement"))
        .await
        .unwrap();

    assert_eq!(sujet::lister(&db, Some("valeur-de-concept")).await.unwrap().len(), 2);
    assert_eq!(sujet::lister(&db, Some("etat-de-recette")).await.unwrap().len(), 1);
    assert_eq!(sujet::lister(&db, None).await.unwrap().len(), 3);
}

/// **Test structurel** — un sujet ne porte aucune donnée.
///
/// « L'état d'une recette » est un sujet ; la recette est ailleurs. Si la table
/// portait une valeur, deux vues du même sujet devraient s'accorder sur son
/// contenu — et le nœud OU du graphe n'existerait plus.
#[test]
fn un_sujet_nomme_et_ne_porte_rien() {
    let migration = include_str!("../migrations/0038_sujet_presentable.sql");
    let colonnes = migration
        .lines()
        .skip_while(|l| !l.contains("CREATE TABLE sujet_presentable"))
        .take_while(|l| !l.trim_start().starts_with("CREATE UNIQUE INDEX"))
        .collect::<Vec<_>>()
        .join("\n");

    for porteur in ["valeur", "contenu", "donnee", "données", "payload", "json"] {
        assert!(
            !colonnes.to_lowercase().contains(porteur),
            "`{porteur}` apparaît dans les colonnes : un sujet nomme, il ne porte rien"
        );
    }
}

/// Retirer un sujet est possible — et c'est une décision, pas un accident.
#[tokio::test]
async fn un_sujet_se_retire() {
    let db = base().await;
    genre(&db, "valeur-de-concept").await;
    sujet::declarer(&db, &nouveau("valeur-de-concept", "stack", "Stack")).await.unwrap();
    sujet::retirer(&db, "stack").await.unwrap();
    assert!(sujet::par_code(&db, "stack").await.unwrap().is_none());
}
