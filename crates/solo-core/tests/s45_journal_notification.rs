//! Test de session **S45** — phase D, tâche `archi-journal-notification`.
//!
//! « Permettre aux couches hautes de **demander au journal ce qui a changé
//! depuis leur dernier passage, au lieu d'être appelées**. **Le magasin continue
//! d'ignorer que l'interface existe.** Effort minime, puisque le journal est
//! déjà construit pour la réconciliation. »
//!
//! La seconde phrase est la vraie exigence, et c'est une exigence
//! d'architecture : le sens de l'appel. Un magasin qui rappelle ses auditeurs
//! sait qu'ils existent, doit les tenir, les survivre et les ordonner — et
//! aucune des quatre implémentations visées ne saurait le faire pareil.

use solo_core::db::{self, Db};
use solo_core::journal::{self, Depart};
use solo_core::magasin::{ElementCanonique, Magasin, MagasinSqlite};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s45_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> String {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Notification".into(),
            chemin: format!("/tmp/s45p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .uid
}

fn element(uid: &str, projet_uid: &str) -> ElementCanonique {
    ElementCanonique {
        uid: uid.into(),
        projet_uid: projet_uid.into(),
        type_code: "note".into(),
        cle: Some(uid.into()),
        valeur: "\"x\"".into(),
        source: "test".into(),
    }
}

// ── L'exigence d'architecture ───────────────────────────────────────────────

/// **Le magasin continue d'ignorer que l'interface existe.** Aucun auditeur,
/// aucun rappel, aucune notification : le contrat reste trois verbes, et les
/// couches hautes viennent demander.
#[test]
fn le_magasin_ignore_toujours_qui_le_lit() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/magasin.rs"),
    )
    .unwrap();
    let production: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for pousser in [
        "abonne",
        "callback",
        "listener",
        "observateur",
        "fn notifier",
        "Sender",
        "broadcast",
    ] {
        assert!(
            !production.contains(pousser),
            "« {pousser} » ferait du magasin quelqu'un qui sait qui l'écoute"
        );
    }
    let bloc = source
        .split("pub trait Magasin")
        .nth(1)
        .unwrap()
        .split("\n}")
        .next()
        .unwrap();
    assert_eq!(bloc.matches("fn ").count(), 3, "toujours trois verbes");
}

// ── Ce que l'abonnement donne ───────────────────────────────────────────────

/// Un lecteur demande ce qui a changé **depuis son dernier passage**, et lui
/// seul avance.
#[tokio::test]
async fn chaque_lecteur_a_son_propre_curseur() {
    let db = base().await;
    let p = projet(&db).await;
    let m = MagasinSqlite::nouveau(&db);

    journal::s_abonner(&db, &m, "interface", Depart::Origine).await.unwrap();
    journal::s_abonner(&db, &m, "orchestrateur", Depart::Origine).await.unwrap();

    m.porter(&[element("uid-a", &p), element("uid-b", &p)]).await.unwrap();

    // L'interface lit et accuse ; l'orchestrateur n'a rien fait.
    let vu = journal::nouveautes(&db, &m, "interface").await.unwrap();
    assert_eq!(vu.evenements.len(), 2);
    journal::accuser(&db, "interface", vu.a_accuser.unwrap()).await.unwrap();

    assert!(journal::nouveautes(&db, &m, "interface").await.unwrap().evenements.is_empty());
    assert_eq!(
        journal::nouveautes(&db, &m, "orchestrateur").await.unwrap().evenements.len(),
        2,
        "l'avancement de l'un ne consomme rien pour l'autre"
    );
    db.close().await;
}

/// **Le curseur n'avance que sur accusé de réception.** Un lecteur qui tombe
/// entre la lecture et le traitement retrouve les mêmes événements : mieux vaut
/// les revoir que les perdre, puisqu'ils sont idempotents (S42).
#[tokio::test]
async fn lire_sans_accuser_ne_perd_rien() {
    let db = base().await;
    let p = projet(&db).await;
    let m = MagasinSqlite::nouveau(&db);
    journal::s_abonner(&db, &m, "fragile", Depart::Origine).await.unwrap();
    m.porter(&[element("uid-a", &p)]).await.unwrap();

    // Trois lectures sans accusé : trois fois la même chose.
    for _ in 0..3 {
        assert_eq!(
            journal::nouveautes(&db, &m, "fragile").await.unwrap().evenements.len(),
            1
        );
    }
    let vu = journal::nouveautes(&db, &m, "fragile").await.unwrap();
    journal::accuser(&db, "fragile", vu.a_accuser.unwrap()).await.unwrap();
    assert!(journal::nouveautes(&db, &m, "fragile").await.unwrap().evenements.is_empty());
    db.close().await;
}

/// **Un lecteur dit d'où il part**, on ne le devine pas : un écran qui s'ouvre
/// ne veut pas rejouer tout l'historique, une ingestion incrémentale qui
/// démarre ne veut rien manquer.
#[tokio::test]
async fn un_lecteur_dit_d_ou_il_part() {
    let db = base().await;
    let p = projet(&db).await;
    let m = MagasinSqlite::nouveau(&db);
    m.porter(&[element("uid-a", &p), element("uid-b", &p)]).await.unwrap();

    let ecran = journal::s_abonner(&db, &m, "ecran", Depart::Maintenant).await.unwrap();
    let ingestion = journal::s_abonner(&db, &m, "ingestion", Depart::Origine).await.unwrap();
    assert_eq!(ecran.rang, 2, "l'écran part de maintenant");
    assert_eq!(ingestion.rang, 0, "l'ingestion part du début");

    assert!(journal::nouveautes(&db, &m, "ecran").await.unwrap().evenements.is_empty());
    assert_eq!(
        journal::nouveautes(&db, &m, "ingestion").await.unwrap().evenements.len(),
        2
    );

    // Et ce qui arrive ensuite est vu par les deux.
    m.porter(&[element("uid-c", &p)]).await.unwrap();
    assert_eq!(journal::nouveautes(&db, &m, "ecran").await.unwrap().evenements.len(), 1);
    db.close().await;
}

/// Réinscrire ne remet pas le curseur à zéro — ce serait tout retraiter à chaque
/// redémarrage, c'est-à-dire l'inverse de ce qu'un curseur persistant sert à
/// éviter.
#[tokio::test]
async fn se_reinscrire_ne_remet_pas_le_curseur_a_zero() {
    let db = base().await;
    let p = projet(&db).await;
    let m = MagasinSqlite::nouveau(&db);
    journal::s_abonner(&db, &m, "stable", Depart::Origine).await.unwrap();
    m.porter(&[element("uid-a", &p)]).await.unwrap();
    let vu = journal::nouveautes(&db, &m, "stable").await.unwrap();
    journal::accuser(&db, "stable", vu.a_accuser.unwrap()).await.unwrap();

    // Redémarrage : le lecteur se réinscrit comme au premier jour.
    let apres = journal::s_abonner(&db, &m, "stable", Depart::Origine).await.unwrap();
    assert_eq!(apres.rang, 1, "le curseur a survécu");
    assert!(journal::nouveautes(&db, &m, "stable").await.unwrap().evenements.is_empty());
    db.close().await;
}

/// Un accusé plus ancien ne fait pas reculer le curseur : retraiter se demande
/// explicitement, ça ne s'obtient pas par un accusé en retard qui aurait doublé
/// un autre.
#[tokio::test]
async fn un_accuse_en_retard_ne_fait_pas_reculer() {
    let db = base().await;
    let p = projet(&db).await;
    let m = MagasinSqlite::nouveau(&db);
    journal::s_abonner(&db, &m, "lecteur", Depart::Origine).await.unwrap();
    m.porter(&[element("uid-a", &p), element("uid-b", &p)]).await.unwrap();

    journal::accuser(&db, "lecteur", 2).await.unwrap();
    journal::accuser(&db, "lecteur", 1).await.unwrap();
    assert_eq!(journal::abonnement(&db, "lecteur").await.unwrap().unwrap().rang, 2);
    db.close().await;
}

/// Demander pour un lecteur inconnu est **refusé**, et le message dit quoi
/// faire : c'est le pendant de « on ne devine pas d'où il part ».
#[tokio::test]
async fn un_lecteur_inconnu_est_refuse_avec_le_mode_d_emploi() {
    let db = base().await;
    let m = MagasinSqlite::nouveau(&db);
    let erreur = journal::nouveautes(&db, &m, "fantome")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("n'est pas inscrit"), "{erreur}");
    assert!(erreur.contains("origine ou maintenant"), "{erreur}");
    db.close().await;
}

/// Le curseur d'un lecteur **ne voyage pas** (S41) : le transporter ferait
/// croire à une autre machine qu'elle a déjà traité ce qu'elle n'a jamais vu.
#[test]
fn un_curseur_de_lecture_ne_voyage_pas() {
    assert_eq!(
        solo_core::extraction::nature("abonne"),
        Some(solo_core::extraction::Nature::Derive)
    );
    assert!(!solo_core::extraction::perimetre().contains(&"abonne"));
}

/// Ce que voit un lecteur, ce sont les **phrases** du récit (S42), pas des
/// lignes de base : la couche haute n'a pas à savoir comment le journal est
/// rangé.
#[tokio::test]
async fn ce_qu_un_lecteur_recoit_est_deja_lisible() {
    let db = base().await;
    let p = projet(&db).await;
    let m = MagasinSqlite::nouveau(&db);
    journal::s_abonner(&db, &m, "interface", Depart::Origine).await.unwrap();
    m.porter(&[element("uid-a", &p)]).await.unwrap();

    let vu = journal::nouveautes(&db, &m, "interface").await.unwrap();
    assert_eq!(vu.abonne, "interface");
    assert!(vu.evenements[0].phrase.contains("élément porté"), "{}", vu.evenements[0].phrase);
    assert_eq!(vu.a_accuser, Some(vu.evenements[0].rang));
    db.close().await;
}
