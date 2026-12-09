//! Test de session **S12** — phase D, tâche d'idéation `archi-source-saisie`.
//!
//! Spécimen 1 des trois du Socle. L'attendu écrit dans l'idéation est en cinq
//! mots : **« une source sans nom entre et se relie »**. Les deux moitiés
//! comptent, et la seconde est la seule qui prouve quelque chose : entrer, une
//! ligne d'`INSERT` sait le faire ; se relier suppose que la saisie soit
//! devenue un élément **comme les autres**, citable par un fichier écrit à la
//! main qui ne sait rien d'elle.
//!
//! Ce que ce spécimen cherche à casser : toute hypothèse de fichier restée dans
//! le contrat d'entrée de S11.

use serde_json::Value;

use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service::{self as projets, Saisie};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s12_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

/// Un projet dont le `.solo/` est un dossier temporaire vide, prêt à recevoir
/// des fichiers de test.
async fn projet(db: &Db) -> (i64, std::path::PathBuf) {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let racine = std::env::temp_dir().join(format!("solo_s12_projet_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(racine.join(".solo")).unwrap();
    let id = projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Saisie".into(),
            chemin: racine.to_string_lossy().to_string(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
    (id, racine)
}

// ── « Une source sans nom entre… » ──────────────────────────────────────────

#[tokio::test]
async fn un_texte_devient_un_element_sans_aucun_fichier() {
    let db = base().await;
    let (p, _racine) = projet(&db).await;

    projets::saisir(
        &db,
        p,
        &Saisie {
            texte: "penser à remettre `incremental = true` quand le disque respirera".into(),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 1);
    let e = &elements[0];
    assert_eq!(e.type_code, "note");
    assert_eq!(e.source, "saisie");
    // Le point du spécimen : aucun repère. Un chemin ici voudrait dire que la
    // béquille est revenue déguisée.
    assert_eq!(e.repere_origine, None);
    assert_eq!(e.cle, None);
    assert!(!e.uid.is_empty());
    db.close().await;
}

#[tokio::test]
async fn une_saisie_vide_n_entre_pas() {
    let db = base().await;
    let (p, _racine) = projet(&db).await;

    assert!(projets::saisir(
        &db,
        p,
        &Saisie {
            texte: "\n   \t ".into(),
            ..Default::default()
        }
    )
    .await
    .is_err());

    assert!(projets::lister_connaissance(&db, p).await.unwrap().is_empty());
    db.close().await;
}

/// La saisie produit **la même forme** qu'un fichier. Sans cela, chaque
/// consommateur en aval (rendu, relations, régénération) gagnerait un cas
/// particulier « saisie » — le contrat commun n'aurait déplacé le problème que
/// d'un cran.
#[tokio::test]
async fn une_saisie_a_la_meme_forme_qu_un_element_de_fichier() {
    let db = base().await;
    let (p, racine) = projet(&db).await;

    std::fs::write(
        racine.join(".solo").join("fiche.md"),
        "---\ntitre: Fiche\n---\n\nUn projet de test.\n",
    )
    .unwrap();
    projets::ingerer_projet(&db, p).await.unwrap();
    projets::saisir(
        &db,
        p,
        &Saisie {
            texte: "une remarque".into(),
            titre: Some("Remarque".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    let cles = |t: &str| -> Vec<String> {
        let e = elements.iter().find(|e| e.type_code == t).unwrap();
        let v: Value = serde_json::from_str(&e.valeur).unwrap();
        let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
        k.sort();
        k
    };
    assert_eq!(cles("fiche"), cles("note"), "formes divergentes");
    assert_eq!(cles("note"), vec!["corps".to_string(), "props".to_string()]);
    db.close().await;
}

// ── « …et se relie » ────────────────────────────────────────────────────────

/// Le vrai test du spécimen : un fichier écrit à la main cite une saisie par son
/// code, et le lien se crée. La table d'alias (`archi-id-alias`) ne demande pas
/// d'où vient un élément — ce test le vérifie au lieu de le supposer.
#[tokio::test]
async fn un_fichier_peut_citer_une_saisie_par_son_code() {
    let db = base().await;
    let (p, racine) = projet(&db).await;

    projets::saisir(
        &db,
        p,
        &Saisie {
            texte: "l'agent doit démarrer avec la session, pas avec la fenêtre".into(),
            type_code: Some("action".into()),
            code: Some("agent-au-demarrage".into()),
            titre: None,
        },
    )
    .await
    .unwrap();

    // Un fichier ordinaire, qui ne sait rien de la saisie sinon son code.
    std::fs::create_dir_all(racine.join(".solo").join("idee")).unwrap();
    std::fs::write(
        racine.join(".solo").join("idee").join("clusters.md"),
        "::: niveau\n---\ncode: demarrage-session\n---\nDémarrage\n:::\n\n\
         ::: relations\n---\nliens:\n  - de: demarrage-session\n    type: depend_de\n    \
         vers: agent-au-demarrage\n---\n:::\n",
    )
    .unwrap();
    projets::ingerer_projet(&db, p).await.unwrap();

    let (source_cle, cible_cle, source_canal): (String, String, String) = sqlx::query_as(
        "SELECT s.cle, c.cle, c.source FROM element_relation r \
         JOIN element_connaissance s ON s.id = r.source_id \
         JOIN element_connaissance c ON c.id = r.cible_id \
         WHERE r.type = 'depend_de'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(source_cle, "demarrage-session");
    assert_eq!(cible_cle, "agent-au-demarrage");
    // La cible du lien est bien la saisie : un fichier a cité une source qui n'a
    // ni nom ni emplacement, et le lien tient.
    assert_eq!(source_canal, "saisie");

    // Et aucune anomalie : le code cité n'est pas orphelin.
    assert_eq!(solo_core::anomalie::compter(&db, p).await.unwrap(), 0);
    db.close().await;
}

/// Ré-saisir la même désignation met à jour l'élément au lieu d'en créer un
/// second — la dédup ne dépend pas non plus de la source.
#[tokio::test]
async fn une_saisie_designee_se_met_a_jour() {
    let db = base().await;
    let (p, _racine) = projet(&db).await;

    for texte in ["première version", "seconde version"] {
        projets::saisir(
            &db,
            p,
            &Saisie {
                texte: texte.into(),
                code: Some("note-du-jour".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    }

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 1);
    assert!(elements[0].valeur.contains("seconde version"));
    assert_eq!(solo_core::anomalie::compter(&db, p).await.unwrap(), 0);
    db.close().await;
}
