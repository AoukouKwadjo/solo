//! La fiche modifiée dans Solo (le crayon d'une section) : réécrite seulement si
//! le fichier est encore celui dont la modification est partie. Ce que le
//! projet — ou Claude — y a changé entre-temps ne s'écrase pas, et un appareil
//! ne fait que proposer.

use serde_json::json;

use solo_agent::capacites::Capacites;
use solo_agent::ipc;

const FICHE: &str = "---\ntitre: Démo\n---\n\n::: probleme\nAvant.\n:::\n";

#[tokio::test]
async fn la_fiche_se_reecrit_depuis_sa_base_et_refuse_une_base_perimee() {
    let db = solo_core::db::connect_test().await;
    let dossier = std::env::temp_dir().join(format!(
        "solo_fiche_{}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(dossier.join(".solo")).unwrap();
    let fichier = dossier.join(".solo").join("fiche.md");
    std::fs::write(&fichier, FICHE.replace('\n', "\r\n")).unwrap();
    let machine = Capacites::machine();
    let p = ipc::appeler(
        &db,
        &machine,
        "creer_projet",
        json!({ "nouveau": { "nom": "Fiche", "chemin": dossier.to_string_lossy(), "type_projet": null, "description": null } }),
    )
    .await
    .unwrap()["id"]
        .as_i64()
        .unwrap();

    // Un appareil n'écrit pas le disque : il propose.
    let refus = ipc::appeler(&db, &Capacites::appareil(), "ecrire_fiche", json!({ "projetId": p, "texte": "x", "base": FICHE }))
        .await;
    assert!(refus.is_err(), "un appareil a écrit la fiche");
    assert_eq!(std::fs::read_to_string(&fichier).unwrap(), FICHE.replace('\n', "\r\n"));

    // La base vaut le fichier (fins de ligne ignorées) : réécrit, puis relu.
    let nouveau = FICHE.replace("Avant.", "Après.");
    ipc::appeler(&db, &machine, "ecrire_fiche", json!({ "projetId": p, "texte": nouveau, "base": FICHE }))
        .await
        .unwrap();
    assert_eq!(std::fs::read_to_string(&fichier).unwrap(), nouveau);
    let versions = ipc::appeler(&db, &machine, "versions_fiche", json!({ "projetId": p })).await.unwrap();
    assert!(
        versions.to_string().contains("Après."),
        "la fiche réécrite n'a pas été relue : {versions}"
    );

    // Partie d'un texte que le projet a changé depuis : refusée, rien n'est écrasé.
    let refus = ipc::appeler(
        &db,
        &machine,
        "ecrire_fiche",
        json!({ "projetId": p, "texte": FICHE.replace("Avant.", "Autre."), "base": FICHE }),
    )
    .await;
    assert!(refus.is_err(), "une base périmée a écrasé la fiche");
    assert_eq!(std::fs::read_to_string(&fichier).unwrap(), nouveau);
}
