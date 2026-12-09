//! Test de session **S13** — phase D, tâche d'idéation `archi-source-tableur`.
//!
//! Spécimen 2 des trois du Socle. Attendu de l'idéation : **« 1 entrée, N
//! éléments identifiés »**.
//!
//! L'hypothèse cassée ici est celle que la saisie directe partageait encore avec
//! le fichier — *une entrée produit un élément racine*. Elle est écrite noir sur
//! blanc dans le contrat de connaissance, et c'est le genre d'hypothèse qui ne
//! se voit pas tant qu'une seule forme de source existe.

use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service::{self as projets, Colonne, Mapping};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s13_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Tableur".into(),
            chemin: format!("/tmp/s13-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

fn mapping() -> Mapping {
    Mapping {
        type_code: "tache".into(),
        separateur: Some(";".into()),
        colonne_cle: Some("id".into()),
        colonne_corps: Some("description".into()),
        concepts_requis: false,
        colonnes: vec![
            Colonne {
                colonne: "titre".into(),
                vers: "titre".into(),
            },
            Colonne {
                colonne: "etat".into(),
                vers: "statut".into(),
            },
        ],
    }
}

/// Une feuille de 120 lignes — assez pour que « une entrée = un élément » soit
/// une erreur visible plutôt qu'une nuance.
fn feuille(lignes: usize) -> String {
    let mut csv = String::from("id;titre;etat;description\n");
    for i in 1..=lignes {
        csv.push_str(&format!("t{i};Tâche {i};ouvert;description de la tâche {i}\n"));
    }
    csv
}

// ── « 1 entrée, N éléments » ────────────────────────────────────────────────

#[tokio::test]
async fn une_seule_entree_produit_cent_vingt_elements() {
    let db = base().await;
    let p = projet(&db).await;

    let import = projets::importer_tableur(&db, p, &feuille(120), &mapping())
        .await
        .unwrap();
    assert_eq!(import.elements, 120);
    assert_eq!(import.ecarts, 0);

    // **Une** ingestion : la feuille compte pour une entrée, pas pour 120.
    let ingestions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ingestion WHERE projet_id = ?")
        .bind(p)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(ingestions, 1);

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 120);
    assert!(elements.iter().all(|e| e.source == "tableur"));
    // 120 identités distinctes, attribuées à l'entrée comme pour n'importe quelle
    // autre source (`archi-id-interne`).
    let uids: std::collections::HashSet<&str> =
        elements.iter().map(|e| e.uid.as_str()).collect();
    assert_eq!(uids.len(), 120);
    db.close().await;
}

/// « N éléments **identifiés** » : chaque ligne est citable par son code, comme
/// un élément de fichier. Le test le vérifie par la table d'alias, qui est le
/// seul endroit où une désignation devient une identité.
#[tokio::test]
async fn chaque_ligne_est_citable_par_son_code() {
    let db = base().await;
    let p = projet(&db).await;

    projets::importer_tableur(&db, p, &feuille(3), &mapping())
        .await
        .unwrap();

    let alias = solo_core::alias::lister(&db, p).await.unwrap();
    assert_eq!(alias.len(), 3);
    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    let t2 = elements.iter().find(|e| e.cle.as_deref() == Some("t2")).unwrap();
    assert_eq!(
        solo_core::alias::resoudre(&db, p, "t2").await.unwrap().as_deref(),
        Some(t2.uid.as_str())
    );
    db.close().await;
}

#[tokio::test]
async fn reimporter_la_meme_feuille_ne_duplique_rien() {
    let db = base().await;
    let p = projet(&db).await;

    projets::importer_tableur(&db, p, &feuille(10), &mapping())
        .await
        .unwrap();
    // Un export refait le lendemain, avec une valeur corrigée.
    let corrigee = feuille(10).replace("Tâche 4;ouvert", "Tâche 4;clos");
    projets::importer_tableur(&db, p, &corrigee, &mapping())
        .await
        .unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 10, "la dédup par désignation doit tenir");
    let t4 = elements.iter().find(|e| e.cle.as_deref() == Some("t4")).unwrap();
    assert!(t4.valeur.contains("clos"));
    db.close().await;
}

// ── Ce qui n'entre pas laisse une trace (l'acquis de S10, appliqué ici) ─────

#[tokio::test]
async fn une_colonne_non_reclamee_est_consignee_au_lieu_d_etre_perdue() {
    let db = base().await;
    let p = projet(&db).await;

    // 300 budgets qu'aucune règle ne réclame : le cas coûteux, parce que
    // l'import « réussit » et que personne ne voit ce qui manque.
    let mut csv = String::from("id;titre;etat;description;budget\n");
    for i in 1..=3 {
        csv.push_str(&format!("t{i};T{i};ouvert;d{i};{}00\n", i * 4));
    }

    let import = projets::importer_tableur(&db, p, &csv, &mapping()).await.unwrap();
    assert_eq!(import.elements, 3);
    assert_eq!(import.ecarts, 1);

    let anomalies = solo_core::anomalie::lister(&db, p).await.unwrap();
    let a = anomalies
        .iter()
        .find(|a| a.code == "budget")
        .expect("la colonne oubliée doit être nommée");
    assert!(
        a.detail.contains("Ajoute-la au mapping"),
        "le détail doit dire quoi faire, eu : {}",
        a.detail
    );

    // Corriger le mapping fait disparaître l'écart : un signal qu'on ne peut pas
    // éteindre finit par être ignoré (leçon de S10).
    let mut m = mapping();
    m.colonnes.push(Colonne {
        colonne: "budget".into(),
        vers: "budget".into(),
    });
    let import = projets::importer_tableur(&db, p, &csv, &m).await.unwrap();
    assert_eq!(import.ecarts, 0);
    assert_eq!(solo_core::anomalie::compter(&db, p).await.unwrap(), 0);
    db.close().await;
}

/// Deux lignes qui revendiquent le même identifiant : le conflit passe par le
/// même dispositif que partout ailleurs (`archi-id-validation`), sans une ligne
/// de code propre au tableur.
#[tokio::test]
async fn un_identifiant_duplique_dans_la_feuille_est_signale() {
    let db = base().await;
    let p = projet(&db).await;

    let csv = "id;titre;etat;description\n\
               t1;Premier;ouvert;a\n\
               t1;Homonyme;ouvert;b\n";
    projets::importer_tableur(&db, p, csv, &mapping()).await.unwrap();

    let anomalies = solo_core::anomalie::lister(&db, p).await.unwrap();
    assert!(
        anomalies
            .iter()
            .any(|a| a.genre == solo_core::anomalie::CODE_DUPLIQUE && a.code == "t1"),
        "le doublon doit être consigné, eu {anomalies:?}"
    );
    // Les deux lignes sont entrées : une anomalie n'est pas fatale.
    assert_eq!(projets::lister_connaissance(&db, p).await.unwrap().len(), 2);
    db.close().await;
}

// ── Le contrat n'a rien concédé ─────────────────────────────────────────────

/// La forme produite reste `{ props, corps }`, comme un fichier et comme une
/// saisie. C'est ce qui permet au rendu et aux relations de ne rien savoir des
/// tableurs.
#[tokio::test]
async fn une_ligne_a_la_meme_forme_que_tout_le_reste() {
    let db = base().await;
    let p = projet(&db).await;

    projets::importer_tableur(&db, p, &feuille(1), &mapping())
        .await
        .unwrap();
    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    let v: serde_json::Value = serde_json::from_str(&elements[0].valeur).unwrap();
    let mut cles: Vec<&String> = v.as_object().unwrap().keys().collect();
    cles.sort();
    assert_eq!(cles, vec!["corps", "props"]);
    assert_eq!(v["props"]["statut"], "ouvert");
    assert_eq!(v["corps"], "description de la tâche 1");
    db.close().await;
}

/// Le contrat **a** été amendé par ce spécimen (la désignation dupliquée dans
/// une même entrée), mais l'amendement est une règle **générale** : aucune
/// notion propre au tableur n'a déteint sur la porte.
///
/// On vise donc les **identifiants** du spécimen, pas les mots : « tableur » et
/// « csv » apparaissent dans des commentaires (le premier crédite le spécimen,
/// le second illustre les formats possibles). Citer n'est pas dépendre —
/// importer le module ou manipuler un `Mapping`, si.
#[tokio::test]
async fn aucune_notion_de_tableur_n_a_deteint_sur_le_contrat() {
    let manifeste = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let porte =
        std::fs::read_to_string(manifeste.join("src/projects/service/entree.rs")).unwrap();
    for mot in ["adaptateur_tableur", "Mapping", "Colonne", "separateur", "colonne_"] {
        assert!(
            !porte.contains(mot),
            "la porte d'entrée manipule « {mot} » : une source a déteint sur le contrat"
        );
    }
}

/// L'amendement vaut pour **toutes** les sources, pas pour le tableur : une
/// saisie composite qui répéterait un code doit être arbitrée pareil.
#[tokio::test]
async fn la_regle_des_designations_vaut_pour_toute_source() {
    use solo_core::projects::service::{Entrant, Lot};
    use solo_core::provenance::Provenance;

    let db = base().await;
    let p = projet(&db).await;

    let lot = Lot::nouveau(Provenance::depuis("formulaire", None), "json").avec_elements(vec![
        Entrant::nouveau("reponse", serde_json::json!({ "corps": "un" }))
            .avec_cle(Some("q1".into())),
        Entrant::nouveau("reponse", serde_json::json!({ "corps": "deux" }))
            .avec_cle(Some("q1".into())),
    ]);
    projets::admettre(&db, p, &lot).await.unwrap();

    // Les deux entrent, le premier garde le nom, et l'ambiguïté est écrite.
    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 2);
    assert_eq!(
        elements.iter().filter(|e| e.cle.as_deref() == Some("q1")).count(),
        1
    );
    assert_eq!(solo_core::anomalie::compter(&db, p).await.unwrap(), 1);
    db.close().await;
}
