//! `/solo-acces` écrit `.solo/acces.md` ; l'onglet Lancement en tire une tuile
//! par accès, et Projet › Identifiants range le coffre par accès
//! (`src/features/acces/acces.ts`).
//!
//! L'exemple est pris **dans la commande elle-même**, et le fichier de Solo est
//! ingéré tel qu'il est versionné : si le format documenté change sans que
//! l'ingestion suive, ce test le dit. Le dépôt public ne porte pas `.solo/`
//! (la connaissance de Solo reste dans le dépôt privé) : ce second test s'y
//! passe alors de lui.

use serde_json::Value;

use solo_core::db::{self, Db};
use solo_core::projects::model::{ElementConnaissance, NouveauProjet};
use solo_core::projects::service as projets;

const COMMANDE: &str = include_str!("../templates/claude/commands/solo-acces.md");

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn dossier(nom: &str) -> std::path::PathBuf {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!(
        "solo_acces_{nom}_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

async fn base() -> Db {
    db::connect(&dossier("db").join("solo.db")).await.unwrap()
}

/// Le bloc ```md de la commande : le fichier d'exemple entier.
fn exemple() -> String {
    let commande = COMMANDE.replace("\r\n", "\n");
    let debut = commande.find("```md\n").expect("la commande documente un exemple") + 6;
    let fin = commande[debut..].find("\n```").expect("l'exemple se ferme") + debut;
    commande[debut..fin].to_string()
}

/// Ingère `contenu` comme `.solo/acces.md` d'un projet neuf, et rend les accès.
async fn ingerer(contenu: &str) -> Vec<Value> {
    let db = base().await;
    let racine = dossier("projet");
    let p = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Accès".into(),
            chemin: racine.to_string_lossy().into(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
    let fichier = racine.join(".solo").join("acces.md");
    std::fs::create_dir_all(fichier.parent().unwrap()).unwrap();
    std::fs::write(&fichier, contenu).unwrap();
    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy()).await.unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    let racine = elements
        .iter()
        .find(|e| e.type_code == "acces" && e.parent_id.is_none())
        .expect("le fichier racine porte le type acces");
    elements
        .iter()
        .filter(|e: &&ElementConnaissance| e.type_code == "acces" && e.parent_id == Some(racine.id))
        .map(|e| serde_json::from_str::<Value>(&e.valeur).unwrap()["props"].clone())
        .collect()
}

#[tokio::test]
async fn l_exemple_de_la_commande_donne_quatre_acces_et_cite_les_secrets_par_leur_cle() {
    let acces = ingerer(&exemple()).await;
    // site, base, administration, app Android livrée en release git.
    assert_eq!(acces.len(), 4);
    assert_eq!(acces[0]["genre"], "web");
    assert_eq!(acces[0]["adresse"], "https://exemple.fr");
    let bd = &acces[1];
    assert_eq!(bd["genre"], "bd");
    assert_eq!(bd["champs"]["port"], 3306);
    assert_eq!(bd["secrets"], serde_json::json!(["DB_PASSWORD"]));
    assert_eq!(acces[2]["genre"], "admin");
    assert_eq!(acces[2]["secrets"], serde_json::json!(["ADMIN_PASSWORD"]));
    assert_eq!(acces[3]["genre"], "android");
    assert_eq!(acces[3]["source"], "git");
}

#[tokio::test]
async fn les_acces_de_solo_s_ingerent_et_ne_portent_aucune_valeur_secrete() {
    let chemin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.solo/acces.md");
    let Ok(acces_de_solo) = std::fs::read_to_string(&chemin) else {
        eprintln!("{} absent (dépôt public) : test sauté", chemin.display());
        return;
    };
    let acces = ingerer(&acces_de_solo).await;
    assert!(acces.len() >= 5, "{acces:?}");
    for a in &acces {
        assert!(a["code"].is_string() && a["nom"].is_string() && a["genre"].is_string(), "{a}");
        // SECURITY: un accès cite des clés, jamais une valeur.
        let texte = a.to_string().to_lowercase();
        for mot in ["password", "mot de passe:", "token:", "secret:"] {
            assert!(!texte.contains(mot), "{mot} dans {a}");
        }
    }
}
