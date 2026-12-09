//! Documents › Notes : une note écrite dans Solo part dans `.solo/notes/`, ce
//! que l'IA du projet y écrit revient, et quand les deux ont bougé, rien n'est
//! écrasé — c'est la personne qui tranche.

use serde_json::{json, Value};

use solo_agent::capacites::Capacites;
use solo_agent::ipc;
use solo_core::db::Db;

async fn projet() -> (Db, i64, std::path::PathBuf) {
    let db = solo_core::db::connect_test().await;
    let dossier = std::env::temp_dir().join(format!(
        "solo_notes_{}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let p = ipc::appeler(
        &db,
        &Capacites::machine(),
        "creer_projet",
        json!({ "nouveau": { "nom": "Notes", "chemin": dossier.to_string_lossy(), "type_projet": null, "description": null } }),
    )
    .await
    .unwrap()["id"]
        .as_i64()
        .unwrap();
    (db, p, dossier)
}

async fn machine(db: &Db, commande: &str, args: Value) -> Value {
    ipc::appeler(db, &Capacites::machine(), commande, args).await.unwrap()
}

fn etat(liste: &Value, code: &str) -> String {
    liste
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["code"] == code)
        .unwrap_or_else(|| panic!("{code} absente de {liste}"))["etat"]
        .as_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn une_note_fait_l_aller_retour_avec_le_projet() {
    let (db, p, dossier) = projet().await;
    let fichier = dossier.join(".solo/notes/reunion.md");

    let n = machine(&db, "enregistrer_note", json!({ "projetId": p, "titre": "Réunion", "corps": "Premier jet" })).await;
    assert_eq!(n["code"], "reunion");
    assert_eq!(n["etat"], "a-envoyer");

    let r = machine(&db, "synchroniser_notes", json!({ "projetId": p })).await;
    assert_eq!(r["envoyees"], json!(["reunion"]));
    assert!(std::fs::read_to_string(&fichier).unwrap().contains("Premier jet"));
    assert_eq!(etat(&machine(&db, "lister_notes", json!({ "projetId": p })).await, "reunion"), "a-jour");

    // L'IA du projet répond dans le fichier, et en crée une autre.
    std::fs::write(&fichier, "---\ntitre: \"Réunion\"\n---\n\nPremier jet\n\nRéponse de l'IA\n").unwrap();
    std::fs::write(dossier.join(".solo/notes/suite.md"), "---\ntitre: Suite\n---\n\nÀ faire").unwrap();
    assert_eq!(etat(&machine(&db, "lister_notes", json!({ "projetId": p })).await, "reunion"), "a-recevoir");
    let r = machine(&db, "synchroniser_notes", json!({ "projetId": p })).await;
    assert_eq!(r["recues"], json!(["reunion", "suite"]));
    let n = machine(&db, "obtenir_note", json!({ "projetId": p, "code": "reunion" })).await;
    assert!(n["corps"].as_str().unwrap().ends_with("Réponse de l'IA"));

    // La synchronisation générique ne touche pas aux notes.
    machine(&db, "enregistrer_note", json!({ "projetId": p, "code": "reunion", "titre": "Réunion", "corps": "Réécrit dans Solo" })).await;
    machine(&db, "ingerer_projet_connaissance", json!({ "projetId": p })).await;
    let n = machine(&db, "obtenir_note", json!({ "projetId": p, "code": "reunion" })).await;
    assert_eq!(n["corps"], "Réécrit dans Solo", "une note non envoyée a été écrasée par son fichier");
}

#[tokio::test]
async fn un_conflit_n_ecrase_rien_et_se_tranche() {
    let (db, p, dossier) = projet().await;
    let fichier = dossier.join(".solo/notes/plan.md");
    machine(&db, "enregistrer_note", json!({ "projetId": p, "titre": "Plan", "corps": "v1" })).await;
    machine(&db, "synchroniser_notes", json!({ "projetId": p })).await;

    machine(&db, "enregistrer_note", json!({ "projetId": p, "code": "plan", "titre": "Plan", "corps": "v2 Solo" })).await;
    std::fs::write(&fichier, "---\ntitre: Plan\n---\n\nv2 projet\n").unwrap();
    let r = machine(&db, "synchroniser_notes", json!({ "projetId": p })).await;
    assert_eq!(r["conflits"], json!(["plan"]));
    assert!(std::fs::read_to_string(&fichier).unwrap().contains("v2 projet"), "le fichier n'est pas écrasé");
    let n = machine(&db, "obtenir_note", json!({ "projetId": p, "code": "plan" })).await;
    assert_eq!((n["corps"].as_str().unwrap(), n["etat"].as_str().unwrap()), ("v2 Solo", "conflit"));

    let n = machine(&db, "trancher_note", json!({ "projetId": p, "code": "plan", "garder": "projet" })).await;
    assert_eq!((n["corps"].as_str().unwrap(), n["etat"].as_str().unwrap()), ("v2 projet", "a-jour"));

    // Supprimer retire aussi le fichier : sinon il reviendrait.
    machine(&db, "supprimer_note", json!({ "projetId": p, "code": "plan" })).await;
    assert!(!fichier.exists());
    let r = machine(&db, "synchroniser_notes", json!({ "projetId": p })).await;
    assert_eq!(r["recues"], json!([]));
}

#[tokio::test]
async fn un_appareil_ecrit_mais_n_echange_pas_et_un_code_ne_sort_pas_du_dossier() {
    let (db, p, _) = projet().await;
    let tel = Capacites::appareil();
    let n = ipc::appeler(&db, &tel, "enregistrer_note", json!({ "projetId": p, "titre": "Au téléphone", "corps": "x" }))
        .await
        .unwrap();
    assert_eq!(n["etat"], "a-envoyer", "le téléphone ne lit pas le disque");
    assert!(ipc::appeler(&db, &tel, "synchroniser_notes", json!({ "projetId": p })).await.is_err());
    assert_eq!(ipc::proposable("synchroniser_notes"), Some("disque"), "il la propose à la machine");

    for code in ["../../evil", "a/b", "A"] {
        assert!(
            ipc::appeler(&db, &Capacites::machine(), "supprimer_note", json!({ "projetId": p, "code": code })).await.is_err(),
            "{code}"
        );
    }
}

#[tokio::test]
async fn les_notes_de_test_de_solo_entrent_et_leurs_mentions_se_resolvent() {
    let (db, p, dossier) = projet().await;
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.solo/notes");
    if !source.is_dir() {
        // Le dépôt public ne porte pas la connaissance de Solo (`.solo/`).
        eprintln!("{} absent (dépôt public) : test sauté", source.display());
        return;
    }
    let cible = dossier.join(".solo/notes");
    std::fs::create_dir_all(&cible).unwrap();
    for f in std::fs::read_dir(&source).unwrap().flatten() {
        std::fs::copy(f.path(), cible.join(f.file_name())).unwrap();
    }
    let r = machine(&db, "synchroniser_notes", json!({ "projetId": p })).await;
    let recues = r["recues"].as_array().unwrap();
    assert!(recues.len() >= 3, "{r}");
    let liste = machine(&db, "lister_notes", json!({ "projetId": p })).await;
    for n in liste.as_array().unwrap() {
        assert!(n["titre"].as_str().unwrap().contains("données de test"), "{n}");
        assert_eq!(n["etat"], "a-jour");
    }
    let cibles = machine(&db, "cibles_mentions", json!({ "projetId": p })).await;
    let codes: Vec<&str> = cibles.as_array().unwrap().iter().map(|c| c["code"].as_str().unwrap()).collect();
    for c in ["bienvenue-notes", "reunion-mobile", "question-ia"] {
        assert!(codes.contains(&c), "{c} absent de {codes:?}");
    }
    // Les blocs de la note d'accueil sont compris par le parseur de l'ingestion.
    let n = machine(&db, "obtenir_note", json!({ "projetId": p, "code": "bienvenue-notes" })).await;
    let apercu = machine(&db, "analyser_connaissance", json!({ "textes": [n["corps"]] })).await;
    let types: Vec<&str> = apercu[0].as_array().unwrap().iter().map(|b| b["type_code"].as_str().unwrap()).collect();
    for t in ["decision", "tableau", "diagramme"] {
        assert!(types.contains(&t), "{t} absent de {types:?}");
    }
}
