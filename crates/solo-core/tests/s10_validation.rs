//! Test de session **S10** — phase D, tâche d'idéation `archi-id-validation`.
//!
//! « Arrêter l'entrée et le signaler lorsqu'un code est ambigu, dupliqué ou
//! orphelin, au lieu de le laisser disparaître sans trace. »
//!
//! Trois silences existaient dans le code, chacun avec son commentaire d'aveu :
//! `// cle non résolue → lien ignoré`, `// type inconnu → ignoré`, et un
//! `ON CONFLICT DO UPDATE` qui repointait une désignation sans rien dire. Un
//! test par silence levé, plus deux gardes : ne pas crier pour rien, et savoir
//! se taire quand c'est réparé.

use serde_json::json;

use solo_core::anomalie;
use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::provenance::Provenance;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s10_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

/// Crée un projet dont le `.solo/` contient un unique fichier au contenu donné.
async fn projet_avec_fichier(db: &Db, nom: &str, contenu: &str) -> (i64, std::path::PathBuf) {
    let dossier = std::env::temp_dir().join(format!("solo_s10_{nom}_{}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    let sous = dossier.join(".solo").join("idee").join("how-how");
    std::fs::create_dir_all(&sous).unwrap();
    let fichier = sous.join("exemple.md");
    std::fs::write(&fichier, contenu).unwrap();

    let id = projets::creer_projet(
        db,
        &NouveauProjet {
            nom: nom.into(),
            chemin: dossier.to_string_lossy().into(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
    (id, fichier)
}

#[tokio::test]
async fn un_code_orphelin_est_signale_au_lieu_de_disparaitre() {
    // Le cas le plus coûteux : le fichier est correct, l'ingestion réussit, et
    // il manque juste une flèche dans un graphe. Personne ne le voit avant des
    // semaines.
    let db = base().await;
    let (p, fichier) = projet_avec_fichier(
        &db,
        "orphelin",
        "::: action\n---\ncode: tache-a\n---\nA.\n:::\n\
         ::: relations\n---\nliens:\n  - de: tache-a\n    type: depend_de\n    vers: tache-fantome\n---\n:::\n",
    )
    .await;

    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy())
        .await
        .unwrap();
    let n = projets::resoudre_relations(&db, p).await.unwrap();
    assert_eq!(n, 0, "le lien ne doit pas être créé");

    let anomalies = anomalie::lister(&db, p).await.unwrap();
    let orpheline = anomalies
        .iter()
        .find(|a| a.genre == anomalie::CODE_ORPHELIN)
        .expect("l'orphelin doit être consigné");
    assert_eq!(orpheline.code, "tache-fantome");
    assert!(
        orpheline.detail.contains("tache-fantome") && orpheline.detail.contains("tache-a"),
        "le détail doit nommer le lien ET le code fautif : {}",
        orpheline.detail
    );
    db.close().await;
}

#[tokio::test]
async fn un_type_de_relation_inconnu_est_signale() {
    let db = base().await;
    let (p, fichier) = projet_avec_fichier(
        &db,
        "typeinconnu",
        "::: action\n---\ncode: a\n---\nA.\n:::\n\
         ::: action\n---\ncode: b\n---\nB.\n:::\n\
         ::: relations\n---\nliens:\n  - de: a\n    type: ressemble_a\n    vers: b\n---\n:::\n",
    )
    .await;

    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy())
        .await
        .unwrap();
    projets::resoudre_relations(&db, p).await.unwrap();

    let anomalies = anomalie::lister(&db, p).await.unwrap();
    let a = anomalies
        .iter()
        .find(|a| a.genre == anomalie::TYPE_RELATION_INCONNU)
        .expect("le type inconnu doit être consigné");
    assert_eq!(a.code, "ressemble_a");
    assert!(
        a.detail.contains("depend_de"),
        "le détail doit rappeler les types acceptés : {}",
        a.detail
    );
    db.close().await;
}

#[tokio::test]
async fn un_code_duplique_ne_vole_pas_la_designation_du_premier() {
    // Avant : le second écrasait silencieusement le premier, et tous les liens
    // écrits vers ce code pointaient soudain ailleurs. Indétectable.
    let db = base().await;
    let p = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Duplique".into(),
            chemin: "/tmp/s10-duplique".into(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;

    projets::ingerer_element(
        &db,
        p,
        "action",
        Some("meme-code"),
        &json!({ "corps": "le premier" }),
        &Provenance::saisie(),
    )
    .await
    .unwrap();
    let premier = solo_core::alias::resoudre(&db, p, "meme-code")
        .await
        .unwrap()
        .unwrap();

    // Un type différent, la même désignation : deux éléments distincts.
    projets::ingerer_element(
        &db,
        p,
        "note",
        Some("meme-code"),
        &json!({ "corps": "le second" }),
        &Provenance::saisie(),
    )
    .await
    .unwrap();

    let apres = solo_core::alias::resoudre(&db, p, "meme-code")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(apres, premier, "le premier arrivé garde son nom");

    let anomalies = anomalie::lister(&db, p).await.unwrap();
    let a = anomalies
        .iter()
        .find(|a| a.genre == anomalie::CODE_DUPLIQUE)
        .expect("l'ambiguïté doit être consignée");
    assert_eq!(a.code, "meme-code");
    assert!(
        a.detail.contains("Renomme"),
        "le détail doit dire quoi faire : {}",
        a.detail
    );
    db.close().await;
}

#[tokio::test]
async fn un_projet_sain_ne_produit_aucune_anomalie() {
    // Garde inverse : une liste qui crie pour rien devient une liste qu'on ne
    // lit plus, et le bénéfice de la tâche disparaît avec.
    let db = base().await;
    let (p, fichier) = projet_avec_fichier(
        &db,
        "sain",
        "::: action\n---\ncode: a\n---\nA.\n:::\n\
         ::: action\n---\ncode: b\n---\nB.\n:::\n\
         ::: relations\n---\nliens:\n  - de: b\n    type: depend_de\n    vers: a\n---\n:::\n",
    )
    .await;

    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy())
        .await
        .unwrap();
    let n = projets::resoudre_relations(&db, p).await.unwrap();
    assert_eq!(n, 1);
    assert_eq!(anomalie::compter(&db, p).await.unwrap(), 0);
    db.close().await;
}

#[tokio::test]
async fn une_anomalie_corrigee_disparait() {
    // Sans cela, la liste ne se vide jamais et devient un bruit de fond.
    let db = base().await;
    let (p, fichier) = projet_avec_fichier(
        &db,
        "corrige",
        "::: action\n---\ncode: a\n---\nA.\n:::\n\
         ::: relations\n---\nliens:\n  - de: a\n    type: depend_de\n    vers: absent\n---\n:::\n",
    )
    .await;

    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy())
        .await
        .unwrap();
    projets::resoudre_relations(&db, p).await.unwrap();
    assert_eq!(anomalie::compter(&db, p).await.unwrap(), 1);

    // Le développeur corrige son fichier : l'élément manquant existe désormais.
    std::fs::write(
        &fichier,
        "::: action\n---\ncode: a\n---\nA.\n:::\n\
         ::: action\n---\ncode: absent\n---\nMaintenant présent.\n:::\n\
         ::: relations\n---\nliens:\n  - de: a\n    type: depend_de\n    vers: absent\n---\n:::\n",
    )
    .unwrap();
    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy())
        .await
        .unwrap();
    let n = projets::resoudre_relations(&db, p).await.unwrap();

    assert_eq!(n, 1, "le lien entre enfin");
    assert_eq!(
        anomalie::compter(&db, p).await.unwrap(),
        0,
        "et l'anomalie ne doit plus être affichée"
    );
    db.close().await;
}

#[tokio::test]
async fn la_meme_anomalie_constatee_dix_fois_reste_une_ligne() {
    let db = base().await;
    let (p, fichier) = projet_avec_fichier(
        &db,
        "repetee",
        "::: action\n---\ncode: a\n---\nA.\n:::\n\
         ::: relations\n---\nliens:\n  - de: a\n    type: depend_de\n    vers: absent\n---\n:::\n",
    )
    .await;

    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy())
        .await
        .unwrap();
    for _ in 0..5 {
        projets::resoudre_relations(&db, p).await.unwrap();
    }
    assert_eq!(anomalie::compter(&db, p).await.unwrap(), 1);
    db.close().await;
}
