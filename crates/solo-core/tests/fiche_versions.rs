//! La fiche projet : synchronisée par sa catégorie, et versionnée par ses
//! synchronisations (2026-12-02).
//!
//! Deux promesses, une par test :
//! 1. synchroniser la catégorie `fiche` **relit** `.solo/fiche.md` — avant, la
//!    purge du « miroir du dossier » l'effaçait sans le relire ;
//! 2. une version = une synchronisation qui a **changé** le fichier.

use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn dossier_jetable(prefixe: &str) -> std::path::PathBuf {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!(
        "solo_fiche_{prefixe}_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

async fn base() -> Db {
    db::connect(&dossier_jetable("db").join("solo.db")).await.unwrap()
}

/// Un projet dont le dossier contient `.solo/fiche.md` avec `contenu`.
async fn projet_avec_fiche(db: &Db, contenu: &str) -> (i64, std::path::PathBuf) {
    let racine = dossier_jetable("projet");
    std::fs::create_dir_all(racine.join(".solo")).unwrap();
    std::fs::write(racine.join(".solo").join("fiche.md"), contenu).unwrap();
    let id = projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Fiche".into(),
            chemin: racine.to_string_lossy().into_owned(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
    (id, racine)
}

const V1: &str = "---\ndescription: \"Première promesse\"\netat: actif\n---\n\n::: titre\nSolo\n:::\n";
const V2: &str = "---\ndescription: \"Seconde promesse\"\netat: actif\n---\n\n::: titre\nSolo\n:::\n\n::: decision\nTauri 2.\n:::\n";

#[tokio::test]
async fn synchroniser_la_categorie_fiche_garde_la_fiche() {
    let db = base().await;
    let (p, _) = projet_avec_fiche(&db, V1).await;

    let n = projets::ingerer_categorie(&db, p, "fiche").await.unwrap();
    assert_eq!(n, 1, "le fichier racine fiche.md est relu");

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    let fiche = elements
        .iter()
        .find(|e| e.type_code == "fiche" && e.parent_id.is_none())
        .expect("la fiche est en base après la synchro de sa catégorie");
    assert_eq!(fiche.repere_origine.as_deref(), Some("fiche.md"));
    db.close().await;
}

#[tokio::test]
async fn une_version_par_synchro_qui_change_la_fiche() {
    let db = base().await;
    let (p, racine) = projet_avec_fiche(&db, V1).await;
    let fichier = racine.join(".solo").join("fiche.md");

    projets::ingerer_categorie(&db, p, "fiche").await.unwrap();
    projets::ingerer_categorie(&db, p, "fiche").await.unwrap(); // rien n'a changé
    std::fs::write(&fichier, V2).unwrap();
    projets::ingerer_categorie(&db, p, "fiche").await.unwrap();
    // La synchro du projet entier compte aussi : même porte, même repère.
    projets::ingerer_projet(&db, p).await.unwrap();

    let versions = projets::versions_fichier(&db, p, "fiche.md").await.unwrap();
    assert_eq!(versions.len(), 2, "trois synchros identiques comptent pour une");

    let (recente, ancienne) = (&versions[0], &versions[1]);
    assert!(recente.actuelle && !ancienne.actuelle);
    assert_eq!((recente.numero, ancienne.numero), (2, 1));
    assert_eq!(recente.props["description"], "Seconde promesse");
    assert_eq!(ancienne.props["description"], "Première promesse");
    let types: Vec<&str> = recente.enfants.iter().map(|e| e.type_code.as_str()).collect();
    assert_eq!(types, ["titre", "decision"], "la version se relit en blocs, prête à rendre");
    db.close().await;
}

#[tokio::test]
async fn les_secrets_n_ont_pas_de_versions() {
    let db = base().await;
    let (p, _) = projet_avec_fiche(&db, V1).await;
    assert!(projets::versions_fichier(&db, p, "secrets.md").await.is_err());
    db.close().await;
}

/// Le gabarit de création écrit une fiche que la page sait lire : la
/// description saisie — guillemets et deux-points compris — arrive intacte
/// dans le front-matter, et le nom devient le bloc `titre`.
#[tokio::test]
async fn la_fiche_de_creation_porte_la_description_saisie() {
    let db = base().await;
    let racine = dossier_jetable("creation");
    let description = "Un outil \"simple\" : il range les factures";
    projets::generer_squelette(
        &projets::InfosSquelette {
            nom: "Facturier".into(),
            chemin: racine.to_string_lossy().into_owned(),
            type_projet: None,
            description: Some(description.into()),
            commandes: vec![],
        },
        Some("solo"),
    )
    .unwrap();
    let p = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Facturier".into(),
            chemin: racine.to_string_lossy().into_owned(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;

    projets::ingerer_categorie(&db, p, "fiche").await.unwrap();
    let versions = projets::versions_fichier(&db, p, "fiche.md").await.unwrap();
    let fiche = versions.first().expect("la fiche de création est versionnée dès sa première synchro");
    assert_eq!(fiche.props["description"], description);
    assert_eq!(fiche.props["etat"], "idee");
    assert_eq!(fiche.enfants[0].type_code, "titre");
    assert_eq!(fiche.enfants[0].corps.trim(), "Facturier");
    db.close().await;
}
