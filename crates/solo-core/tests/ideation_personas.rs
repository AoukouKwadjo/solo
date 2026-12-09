//! `/solo-ideation-personas` écrit ses avis dans un audit ; Persona › Analyses
//! et l'onglet Idéation les retrouvent par `ideation` (front-matter) et par
//! `etape` / `cible` / `verdict` (treemap).
//!
//! Le test prend l'exemple **dans la commande elle-même** : si quelqu'un change
//! le format documenté sans que l'ingestion suive, ce test le dit.

use serde_json::Value;

use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

const COMMANDE: &str = include_str!("../templates/claude/commands/solo-ideation-personas.md");

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn dossier(nom: &str) -> std::path::PathBuf {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!(
        "solo_ideation_personas_{nom}_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

async fn base() -> Db {
    db::connect(&dossier("db").join("solo.db")).await.unwrap()
}

/// Le bloc ```yaml de la commande qui contient `::: treemap`.
fn exemple_treemap() -> String {
    // Le gabarit peut être extrait en CRLF sous Windows (`core.autocrlf`).
    let commande = COMMANDE.replace("\r\n", "\n");
    let debut = commande.find("::: treemap").expect("la commande documente un treemap");
    let fin = commande[debut..].find("\n:::\n").expect("le treemap se ferme") + debut + 4;
    commande[debut..fin].to_string()
}

#[tokio::test]
async fn l_exemple_de_la_commande_arrive_intact_jusqu_a_l_interface() {
    let db = base().await;
    let racine = dossier("projet");
    let p = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Panel".into(),
            chemin: racine.to_string_lossy().into(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;

    let audit = racine.join(".solo/audit");
    std::fs::create_dir_all(&audit).unwrap();
    let fichier = audit.join("ideation-fasogame-personas.md");
    std::fs::write(
        &fichier,
        format!(
            "---\nideation: fasogame\ndate: 2026-11-16\n---\n\n::: titre\nIdéation fasogame jugée par les personas\n:::\n\n{}",
            exemple_treemap()
        ),
    )
    .unwrap();
    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy()).await.unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    let valeur = |e: &solo_core::projects::model::ElementConnaissance| -> Value {
        serde_json::from_str(&e.valeur).unwrap()
    };

    let racine_audit = elements
        .iter()
        .find(|e| e.type_code == "audit" && e.parent_id.is_none())
        .expect("l'audit est une racine de type audit");
    assert_eq!(valeur(racine_audit)["props"]["ideation"], "fasogame");

    let treemap = elements
        .iter()
        .find(|e| e.type_code == "treemap" && e.parent_id == Some(racine_audit.id))
        .expect("le treemap est un enfant de l'audit");
    let props = &valeur(treemap)["props"];
    assert_eq!(props["etape"], "mindmap");
    let noeud = &props["noeuds"][0];
    assert_eq!(noeud["cible"], "fasogame-paiement-momo");
    assert_eq!(noeud["verdict"], "reserve");
    let items: Vec<&str> = noeud["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(items.iter().any(|i| i.contains("P2")), "les avis citent les personas par leur code");
}
