//! Test de session **S5** — phase D, tâche d'idéation `archi-id-interne`.
//!
//! L'énoncé tient en une phrase et pose **quatre** promesses :
//! « un identifiant qui lui est propre — **opaque**, **immuable**, jamais dérivé
//! de son **emplacement** ni **réattribué** ». Chacune est vérifiée ici, et trois
//! le sont par le moteur de base lui-même : une règle qu'un `UPDATE` distrait
//! peut contourner n'est pas une règle.

use solo_core::db::{self, Db};
use solo_core::identite::nouvel_uid;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

// Base jetable, comme dans `tests/db.rs` : `connect_test` n'est pas visible
// depuis un test d'intégration (il vit derrière `cfg(test)` de la bibliothèque).
static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier =
        std::env::temp_dir().join(format!("solo_s5_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db, nom: &str, chemin: &str) -> solo_core::projects::model::Projet {
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: nom.into(),
            chemin: chemin.into(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn un_projet_recoit_son_identite_en_entrant() {
    let db = base().await;
    let p = projet(&db, "Alpha", "/tmp/alpha").await;

    assert_eq!(p.uid.len(), solo_core::identite::LONGUEUR_UID);
    // Opaque : rien du projet ne doit se lire dans son identifiant.
    let uid = p.uid.to_lowercase();
    assert!(!uid.contains("alpha"), "l'identifiant trahit le nom : {uid}");
    assert!(!uid.contains("tmp"), "l'identifiant trahit le chemin : {uid}");
    db.close().await;
}

#[tokio::test]
async fn deux_projets_identiques_ont_des_identites_distinctes() {
    // Le point de la tâche : l'identité ne se **dérive** de rien. Deux projets
    // portant le même nom restent deux choses différentes. (Le chemin, lui, est
    // unique en base — c'est justement le genre de règle métier qu'une identité
    // ne doit pas emprunter.)
    let db = base().await;
    let a = projet(&db, "Meme", "/tmp/meme-a").await;
    let b = projet(&db, "Meme", "/tmp/meme-b").await;
    assert_ne!(a.uid, b.uid);
    db.close().await;
}

#[tokio::test]
async fn l_identite_ne_bouge_pas_quand_le_projet_change() {
    let db = base().await;
    let avant = projet(&db, "Avant", "/tmp/avant").await;

    let modif = solo_core::projects::model::ModifProjet {
        nom: Some("Après".into()),
        description: Some("renommé".into()),
        ..Default::default()
    };
    let apres = projets::modifier_projet(&db, avant.id, &modif).await.unwrap();

    assert_eq!(apres.nom, "Après");
    assert_eq!(apres.uid, avant.uid, "renommer ne change pas l'identité");
    db.close().await;
}

#[tokio::test]
async fn la_base_refuse_une_ligne_sans_identite() {
    // Sans ce refus, un chemin d'écriture oublié introduirait des lignes
    // anonymes, invisibles jusqu'au jour de la synchronisation.
    let db = base().await;
    let erreur = sqlx::query(
        "INSERT INTO projet (nom, chemin, source_detection) VALUES ('x', '/tmp/x', 'manuel')",
    )
    .execute(&db)
    .await
    .unwrap_err()
    .to_string();
    assert!(erreur.contains("obligatoire"), "message inattendu : {erreur}");
    db.close().await;
}

#[tokio::test]
async fn la_base_refuse_de_changer_une_identite() {
    let db = base().await;
    let p = projet(&db, "Immuable", "/tmp/immuable").await;

    let erreur = sqlx::query("UPDATE projet SET uid = ? WHERE id = ?")
        .bind(nouvel_uid())
        .bind(p.id)
        .execute(&db)
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("immuable"), "message inattendu : {erreur}");

    // Et la valeur d'origine est bien restée.
    let relu = projets::obtenir_projet(&db, p.id).await.unwrap().unwrap();
    assert_eq!(relu.uid, p.uid);
    db.close().await;
}

#[tokio::test]
async fn une_identite_n_est_jamais_reattribuee() {
    // Supprimer puis recréer un projet au même nom et au même chemin donne une
    // chose nouvelle : l'identité d'hier ne revient pas.
    let db = base().await;
    let ancien = projet(&db, "Ephemere", "/tmp/ephemere").await;
    let ancien_uid = ancien.uid.clone();

    sqlx::query("DELETE FROM projet WHERE id = ?")
        .bind(ancien.id)
        .execute(&db)
        .await
        .unwrap();

    let nouveau = projet(&db, "Ephemere", "/tmp/ephemere").await;
    assert_ne!(nouveau.uid, ancien_uid);
    db.close().await;
}

#[tokio::test]
async fn l_identite_d_un_element_survit_a_une_re_ingestion() {
    // La promesse qui compte le plus : ré-ingérer le même fichier met à jour la
    // **valeur** des éléments, jamais leur identité. Sans cela, chaque synchro
    // ferait apparaître comme nouveaux des éléments déjà connus ailleurs.
    let db = base().await;
    let p = projet(&db, "Ingestion", "/tmp/ingestion").await;

    let dossier = std::env::temp_dir().join(format!("solo_s5_{}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    let sous = dossier.join(".solo").join("stack");
    std::fs::create_dir_all(&sous).unwrap();
    let fichier = sous.join("technologie.md");
    std::fs::write(
        &fichier,
        "::: analyse\n---\ncode: s5-exemple\n---\nPremière version.\n:::\n",
    )
    .unwrap();

    sqlx::query("UPDATE projet SET chemin = ? WHERE id = ?")
        .bind(dossier.to_string_lossy().to_string())
        .bind(p.id)
        .execute(&db)
        .await
        .unwrap();

    // L'ingestion par chemin attend un chemin absolu : elle en déduit la partie
    // relative à `.solo/`, d'où le type et la clé.
    let abs = fichier.to_string_lossy().to_string();
    projets::ingerer_fichier_chemin(&db, p.id, &abs).await.unwrap();
    let premier = projets::lister_connaissance(&db, p.id).await.unwrap();
    let uids_avant: Vec<String> = premier.iter().map(|e| e.uid.clone()).collect();
    assert!(!uids_avant.is_empty(), "au moins un élément ingéré");

    // Le contenu change, le fichier reste le même.
    std::fs::write(
        &fichier,
        "::: analyse\n---\ncode: s5-exemple\n---\nSeconde version.\n:::\n",
    )
    .unwrap();
    projets::ingerer_fichier_chemin(&db, p.id, &abs).await.unwrap();

    let second = projets::lister_connaissance(&db, p.id).await.unwrap();
    let racine_avant = &premier[0];
    let racine_apres = second
        .iter()
        .find(|e| e.cle == racine_avant.cle)
        .expect("l'élément racine doit toujours exister");
    assert_eq!(
        racine_apres.uid, racine_avant.uid,
        "ré-ingérer ne doit pas refabriquer une identité"
    );
    assert!(
        racine_apres.valeur.contains("Seconde") || second.iter().any(|e| e.valeur.contains("Seconde")),
        "la valeur, elle, doit avoir suivi"
    );

    let _ = std::fs::remove_dir_all(&dossier);
    db.close().await;
}
