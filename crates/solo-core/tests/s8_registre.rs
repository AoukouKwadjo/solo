//! Test de session **S8** — phase D, tâche d'idéation `archi-registre-modules`.
//!
//! « Sortir des listes figées dans le code ce qui devrait être de la donnée.
//! […] **Les ajouter ne recompile rien.** »
//!
//! La dernière phrase est l'énoncé du test : on ajoute une collection **en
//! base**, et le comportement de l'ingestion change — sans recompilation, ce
//! que ce fichier ne pourrait de toute façon pas simuler s'il fallait toucher
//! au binaire.

use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s8_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

/// La liste exacte que portait la constante `COLLECTIONS` avant cette session.
const COLLECTIONS_HISTORIQUES: [&str; 10] = [
    "activite",
    "audit",
    "db-backup",
    "idee-ishikawa",
    "idee-triz",
    "idee-how-how",
    "idee-workflow",
    "idee-mindmap",
    "idee-domaines",
    "idee-techno",
];

/// Ajoutées après coup, par migration (0048, 0052) — jamais en touchant au binaire.
/// La garde ci-dessous reste exacte : elle compare à l'historique **plus** ces
/// ajouts déclarés, si bien qu'une collection apparue ou disparue sans être
/// nommée ici la fait encore échouer.
const COLLECTIONS_AJOUTEES: [&str; 6] = [
    "personas",
    "diagramme-cas-utilisation",
    "diagramme-mct",
    "diagramme-sequence",
    "diagramme-mcd",
    "notes",
];

#[tokio::test]
async fn le_registre_reprend_exactement_l_ancienne_constante() {
    // Garde de migration : si la liste semée diverge de celle du binaire, des
    // fichiers déjà ingérés changeraient de type en silence à la prochaine
    // synchro — et personne ne verrait pourquoi.
    let db = base().await;
    let mut codes = registre::codes(&db, registre::COLLECTION).await.unwrap();
    codes.sort();
    let mut attendus: Vec<String> = COLLECTIONS_HISTORIQUES
        .iter()
        .chain(COLLECTIONS_AJOUTEES.iter())
        .map(|s| s.to_string())
        .collect();
    attendus.sort();
    assert_eq!(codes, attendus);
    db.close().await;
}

#[tokio::test]
async fn les_modules_nommes_par_l_ideation_sont_la() {
    // « Marketing, personas, documentation, intégration continue, conception […]
    // deviennent des lignes de registre. » Ils n'existaient nulle part avant.
    let db = base().await;
    let modules = registre::codes(&db, registre::MODULE).await.unwrap();
    for attendu in [
        "marketing",
        "personas",
        "documentation",
        "ci",
        "conception",
    ] {
        assert!(modules.contains(&attendu.to_string()), "{attendu} absent");
    }
    // Et les modules historiques n'ont pas disparu au passage.
    for existant in ["stack", "db", "git", "idee", "script"] {
        assert!(modules.contains(&existant.to_string()), "{existant} perdu");
    }
    db.close().await;
}

#[tokio::test]
async fn ajouter_une_collection_change_l_ingestion_sans_recompiler() {
    // Le cœur du sujet. `journal/` n'est pas une collection : un fichier daté y
    // produit donc un type par date — un type par jour, ce qu'on ne veut pas.
    // On déclare la collection **en base**, et la règle change.
    let db = base().await;
    let dossier = std::env::temp_dir().join(format!("solo_s8_j_{}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    let sous = dossier.join(".solo").join("journal");
    std::fs::create_dir_all(&sous).unwrap();
    let fichier = sous.join("2026-09-08.md");
    std::fs::write(&fichier, "::: note\n---\ncode: j1\n---\nJournée.\n:::\n").unwrap();

    let p = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Registre".into(),
            chemin: dossier.to_string_lossy().into(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;

    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy())
        .await
        .unwrap();
    let avant = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(
        avant[0].type_code, "journal-2026-09-08",
        "sans déclaration, la date fait partie du type"
    );

    // Une ligne de registre — pas une ligne de code.
    registre::definir(
        &db,
        &NouvelleEntree {
            registre: registre::COLLECTION.into(),
            code: "journal".into(),
            libelle: Some("Journal".into()),
            description: None,
            ordre: 200,
        },
    )
    .await
    .unwrap();

    let fichier2 = sous.join("2026-09-09.md");
    std::fs::write(&fichier2, "::: note\n---\ncode: j2\n---\nLendemain.\n:::\n").unwrap();
    projets::ingerer_fichier_chemin(&db, p, &fichier2.to_string_lossy())
        .await
        .unwrap();

    let apres = projets::lister_connaissance(&db, p).await.unwrap();
    let nouveau = apres
        .iter()
        .find(|e| e.cle.as_deref() == Some("2026-09-09"))
        .expect("le second fichier doit être ingéré");
    assert_eq!(
        nouveau.type_code, "journal",
        "déclarée en base, la collection groupe les dates sous un seul type"
    );

    let _ = std::fs::remove_dir_all(&dossier);
    db.close().await;
}

#[tokio::test]
async fn une_ligne_desactivee_ne_compte_plus_et_peut_revenir() {
    // Désactiver plutôt que supprimer : les éléments déjà ingérés qui s'y
    // réfèrent gardent une explication.
    let db = base().await;
    registre::desactiver(&db, registre::COLLECTION, "audit")
        .await
        .unwrap();
    let codes = registre::codes(&db, registre::COLLECTION).await.unwrap();
    assert!(!codes.contains(&"audit".to_string()));

    // Redéclarer, c'est vouloir de nouveau.
    registre::definir(
        &db,
        &NouvelleEntree {
            registre: registre::COLLECTION.into(),
            code: "audit".into(),
            libelle: Some("Audit".into()),
            description: None,
            ordre: 20,
        },
    )
    .await
    .unwrap();
    let codes = registre::codes(&db, registre::COLLECTION).await.unwrap();
    assert!(codes.contains(&"audit".to_string()));
    db.close().await;
}

#[tokio::test]
async fn inventer_un_registre_ne_demande_rien() {
    // Ni migration, ni code : c'est tout l'intérêt d'une colonne `registre`
    // sans CHECK (la leçon de `ingestion.source`).
    let db = base().await;
    registre::definir(
        &db,
        &NouvelleEntree {
            registre: "canal-de-sortie".into(),
            code: "courriel".into(),
            libelle: Some("Courriel".into()),
            description: None,
            ordre: 10,
        },
    )
    .await
    .unwrap();
    let codes = registre::codes(&db, "canal-de-sortie").await.unwrap();
    assert_eq!(codes, vec!["courriel".to_string()]);
    db.close().await;
}

#[tokio::test]
async fn un_code_vide_est_refuse() {
    let db = base().await;
    let erreur = registre::definir(
        &db,
        &NouvelleEntree {
            registre: registre::MODULE.into(),
            code: "   ".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(erreur.contains("obligatoires"), "message : {erreur}");
    db.close().await;
}
