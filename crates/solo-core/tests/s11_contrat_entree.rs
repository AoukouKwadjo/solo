//! Test de session **S11** — phase D, tâche d'idéation `archi-adaptateur-contrat`.
//!
//! « Définir ce que toute source doit fournir pour entrer — une désignation, un
//! contenu, une provenance — et écrire un adaptateur par source. Ajouter la
//! dictée, un tableur ou une interface externe ne touche alors à aucune autre
//! source. »
//!
//! Quatre affirmations, quatre familles de tests :
//!
//! 1. une source **inédite** entre sans qu'on touche à quoi que ce soit d'autre ;
//! 2. une entrée peut produire **N** éléments — l'hypothèse « une entrée, un
//!    élément » appartient au fichier, pas au modèle ;
//! 3. la désignation est **facultative**, et quand elle est là, les acquis du
//!    thème Identité tiennent toujours (dédup, alias, conflit signalé) ;
//! 4. il n'y a qu'**une porte** : aucun adaptateur n'écrit en base, et la porte
//!    ne sait pas ce qu'est un fichier.
//!
//! Le point 4 est structurel : c'est le seul qui empêche le contrat de se
//! dissoudre à la prochaine source pressée.

use serde_json::json;

use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service::{self as projets, Entrant, Lot};
use solo_core::provenance::Provenance;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s11_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db, chemin: &str) -> i64 {
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Contrat".into(),
            chemin: chemin.into(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

/// Fichier du cœur, lu depuis le dépôt — sert aux gardes structurelles.
fn source(chemin_relatif: &str) -> String {
    let manifeste = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(manifeste.join("src").join(chemin_relatif))
        .unwrap_or_else(|e| panic!("{chemin_relatif} illisible : {e}"))
}

// ── 1. Une source inédite entre sans exception ──────────────────────────────

#[tokio::test]
async fn une_source_inedite_entre_par_la_meme_porte() {
    let db = base().await;
    let p = projet(&db, "/tmp/s11-dictee").await;

    // Une dictée : pas de fichier, pas de chemin, pas d'extension, et un repère
    // qui n'a de sens que pour elle. Rien de tout cela n'est prévu par le cœur.
    let lot = Lot::nouveau(Provenance::depuis("dictee", Some("00:03:12".into())), "texte")
        .avec_charge("il faudrait reprendre le contrat d'entrée")
        .avec_elements(vec![Entrant::nouveau(
            "note",
            json!({ "corps": "il faudrait reprendre le contrat d'entrée" }),
        )]);

    let admission = projets::admettre(&db, p, &lot).await.unwrap();
    assert_eq!(admission.elements, 1);
    assert_eq!(admission.racines.len(), 1);

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 1);
    assert_eq!(elements[0].source, "dictee");
    assert_eq!(elements[0].repere_origine.as_deref(), Some("00:03:12"));
    db.close().await;
}

// ── 2. Une entrée, N éléments ───────────────────────────────────────────────

#[tokio::test]
async fn une_entree_peut_produire_plusieurs_elements() {
    let db = base().await;
    let p = projet(&db, "/tmp/s11-lot").await;

    // Trois racines et un enfant en **une** entrée : c'est ce que fera un
    // tableur, et le contrat doit déjà l'admettre sans contournement.
    let lot = Lot::nouveau(Provenance::depuis("tableur", None), "csv")
        .avec_charge("titre;statut\na;ok\nb;ok\nc;ok")
        .avec_elements(vec![
            Entrant::nouveau("ligne", json!({ "titre": "a" }))
                .avec_enfants(vec![Entrant::nouveau("cellule", json!({ "statut": "ok" }))]),
            Entrant::nouveau("ligne", json!({ "titre": "b" })),
            Entrant::nouveau("ligne", json!({ "titre": "c" })),
        ]);

    let admission = projets::admettre(&db, p, &lot).await.unwrap();
    assert_eq!(admission.elements, 4, "3 racines + 1 enfant");
    assert_eq!(admission.racines.len(), 3);

    // Une seule ingestion, quatre éléments : l'entrée est l'unité, pas l'élément.
    let ingestions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ingestion WHERE projet_id = ?")
        .bind(p)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(ingestions, 1);
    assert_eq!(projets::lister_connaissance(&db, p).await.unwrap().len(), 4);
    db.close().await;
}

// ── 3. La désignation est facultative, les acquis d'Identité tiennent ───────

#[tokio::test]
async fn une_entree_sans_designation_est_admise() {
    let db = base().await;
    let p = projet(&db, "/tmp/s11-anonyme").await;

    let lot = Lot::nouveau(Provenance::saisie(), "json").avec_elements(vec![
        Entrant::nouveau("note", json!({ "corps": "un" })),
        Entrant::nouveau("note", json!({ "corps": "deux" })),
    ]);
    projets::admettre(&db, p, &lot).await.unwrap();

    // Deux éléments distincts : sans désignation, rien ne les confond — et
    // surtout, aucune identité n'est fabriquée à leur place.
    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 2);
    assert!(elements.iter().all(|e| e.cle.is_none()));
    assert_ne!(elements[0].uid, elements[1].uid);
    assert!(solo_core::alias::lister(&db, p).await.unwrap().is_empty());
    db.close().await;
}

#[tokio::test]
async fn une_entree_designee_garde_son_identite_et_sa_designation() {
    let db = base().await;
    let p = projet(&db, "/tmp/s11-designe").await;

    let lot = |corps: &str| {
        Lot::nouveau(Provenance::depuis("formulaire", None), "json").avec_elements(vec![
            Entrant::nouveau("action", json!({ "corps": corps }))
                .avec_cle(Some("archi-adaptateur-contrat".into())),
        ])
    };
    projets::admettre(&db, p, &lot("v1")).await.unwrap();
    let premier = projets::lister_connaissance(&db, p).await.unwrap()[0]
        .uid
        .clone();

    // Ré-admettre la même désignation : un seul élément, la même identité, la
    // valeur à jour. Les trois acquis du thème Identité passent par la porte.
    projets::admettre(&db, p, &lot("v2")).await.unwrap();
    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 1);
    assert_eq!(elements[0].uid, premier);
    assert!(elements[0].valeur.contains("v2"));

    let resolu = solo_core::alias::resoudre(&db, p, "archi-adaptateur-contrat")
        .await
        .unwrap();
    assert_eq!(resolu.as_deref(), Some(premier.as_str()));
    db.close().await;
}

#[tokio::test]
async fn un_conflit_de_designation_reste_signale_quelle_que_soit_la_source() {
    let db = base().await;
    let p = projet(&db, "/tmp/s11-conflit").await;

    // Deux sources différentes revendiquent le même code. La porte étant unique,
    // le conflit se voit — il n'y a pas un contrôle par adaptateur à maintenir.
    let lot = Lot::nouveau(Provenance::saisie(), "json").avec_elements(vec![
        Entrant::nouveau("action", json!({ "corps": "un" })).avec_cle(Some("doublon".into())),
    ]);
    projets::admettre(&db, p, &lot).await.unwrap();

    let autre = Lot::nouveau(Provenance::depuis("dictee", None), "texte").avec_elements(vec![
        Entrant::nouveau("note", json!({ "corps": "deux" })).avec_cle(Some("doublon".into())),
    ]);
    projets::admettre(&db, p, &autre).await.unwrap();

    let anomalies = solo_core::anomalie::lister(&db, p).await.unwrap();
    assert!(
        anomalies
            .iter()
            .any(|a| a.genre == solo_core::anomalie::CODE_DUPLIQUE && a.code == "doublon"),
        "le conflit de désignation doit être consigné, eu {anomalies:?}"
    );
    db.close().await;
}

// ── 4. Une seule porte, et elle ne sait pas ce qu'est un fichier ────────────

#[tokio::test]
async fn aucun_adaptateur_n_ecrit_dans_la_base() {
    let porte = source("projects/service/entree.rs");
    // Garde de la garde : si la porte cesse d'écrire (renommage, déplacement),
    // la vérification ci-dessous deviendrait vraie pour de mauvaises raisons.
    assert!(
        porte.contains("INSERT INTO ingestion"),
        "la porte doit être celle qui écrit l'ingestion"
    );

    let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/projects/service");
    let mut adaptateurs = 0;
    for entree in std::fs::read_dir(&dossier).unwrap().flatten() {
        let nom = entree.file_name().to_string_lossy().to_string();
        if !nom.starts_with("adaptateur_") {
            continue;
        }
        adaptateurs += 1;
        let code = std::fs::read_to_string(entree.path()).unwrap();
        for interdit in [
            "INSERT INTO element_connaissance",
            "INSERT INTO ingestion",
            "upsert_element",
        ] {
            assert!(
                !code.contains(interdit),
                "{nom} contourne la porte d'entrée : il contient « {interdit} »"
            );
        }
    }
    assert!(adaptateurs >= 1, "au moins un adaptateur attendu");
}

#[tokio::test]
async fn la_porte_ne_connait_pas_les_fichiers() {
    let porte = source("projects/service/entree.rs");
    for interdit in ["std::path", "std::fs", "PathBuf", "Path>", "&Path"] {
        assert!(
            !porte.contains(interdit),
            "la porte d'entrée mentionne « {interdit} » : la béquille du chemin \
             est revenue par la fenêtre (cf. archi-id-decouplage-chemin)"
        );
    }
}

/// Le fichier reste **un cas** du contrat, pas le contrat. Ce test échouerait si
/// l'adaptateur fichier retrouvait un chemin privilégié vers la base.
#[tokio::test]
async fn le_fichier_passe_par_le_meme_contrat() {
    let db = base().await;
    let p = projet(&db, "/tmp/s11-fichier").await;

    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let racine = std::env::temp_dir().join(format!("solo_s11_projet_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    let dossier = racine.join(".solo").join("git");
    std::fs::create_dir_all(&dossier).unwrap();
    std::fs::write(dossier.join("branchs.md"), "---\ndefaut: main\n---\n\nBranche main.\n").unwrap();
    sqlx::query("UPDATE projet SET chemin = ? WHERE id = ?")
        .bind(racine.to_string_lossy().to_string())
        .bind(p)
        .execute(&db)
        .await
        .unwrap();

    projets::ingerer_projet(&db, p).await.unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 1);
    // La provenance « fichier » et son repère traversent la porte commune.
    assert_eq!(elements[0].source, "fichier");
    assert_eq!(elements[0].repere_origine.as_deref(), Some("git/branchs.md"));
    db.close().await;
}
