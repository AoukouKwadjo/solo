//! Ajouter un script depuis Lancement : une séquence neuve se crée, une
//! séquence existante s'allonge sans que son texte bouge, et un appareil ne
//! fait que proposer.

use serde_json::json;

use solo_agent::capacites::Capacites;
use solo_agent::ipc;

#[tokio::test]
async fn un_script_se_cree_puis_s_allonge_et_un_appareil_ne_l_ecrit_pas() {
    let db = solo_core::db::connect_test().await;
    let dossier = std::env::temp_dir().join(format!(
        "solo_script_{}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let machine = Capacites::machine();
    let p = ipc::appeler(
        &db,
        &machine,
        "creer_projet",
        json!({ "nouveau": { "nom": "Scripts", "chemin": dossier.to_string_lossy(), "type_projet": null, "description": null } }),
    )
    .await
    .unwrap()["id"]
        .as_i64()
        .unwrap();
    let fichier = dossier.join(".solo").join("script").join("deploiement.md");
    let script = |cmd: &str| {
        json!({ "projetId": p, "script": { "nom": "deploiement", "commandes": [{ "label": "", "cmd": cmd, "auto": true }], "description": "Mise en ligne." } })
    };

    assert!(ipc::appeler(&db, &Capacites::appareil(), "ajouter_script", script("git push")).await.is_err());
    assert!(!fichier.exists(), "un appareil a écrit le script");

    ipc::appeler(&db, &machine, "ajouter_script", script("npm run build")).await.unwrap();
    ipc::appeler(&db, &machine, "ajouter_script", script("git push")).await.unwrap();
    let texte = std::fs::read_to_string(&fichier).unwrap();
    assert!(texte.contains("npm run build") && texte.contains("git push"), "{texte}");
    assert_eq!(texte.matches("Mise en ligne.").count(), 1, "la description d'une séquence existante ne se répète pas");

    // Relu : l'élément `script-deploiement` porte les deux étapes.
    let elements = ipc::appeler(&db, &machine, "lister_connaissance", json!({ "projetId": p })).await.unwrap();
    let s = elements
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["type_code"] == "script-deploiement")
        .unwrap_or_else(|| panic!("script non relu : {elements}"));
    let valeur: serde_json::Value = serde_json::from_str(s["valeur"].as_str().unwrap()).unwrap();
    assert_eq!(valeur["props"]["commandes"].as_array().unwrap().len(), 2);

    // Un nom qui sortirait du dossier est refusé avant toute écriture.
    let refus = ipc::appeler(
        &db,
        &machine,
        "ajouter_script",
        json!({ "projetId": p, "script": { "nom": "../x", "commandes": [{ "label": "x", "cmd": "ls" }] } }),
    )
    .await;
    assert!(refus.is_err());
}
