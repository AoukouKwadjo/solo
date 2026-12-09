//! Mettre à jour les gabarits `.claude/` d'un projet existant (2026-12-03).
//!
//! `generer_squelette` n'écrit que ce qui manque : un projet garde les commandes
//! de sa création. La mise à jour, appelée par l'id du projet en base :
//! 1. hydrate les gabarits avec le projet **tel qu'il est en base aujourd'hui** ;
//! 2. date sa note à Claude par le magasin (le cœur n'a pas d'horloge) ;
//! 3. ne touche pas `.solo/`.

use solo_core::db::{self, Db};
use solo_core::projects::model::{ModifProjet, NouveauProjet};
use solo_core::projects::service::{self as projets, EtatGabarit, InfosSquelette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn dossier_jetable(prefixe: &str) -> std::path::PathBuf {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!(
        "solo_gab_{prefixe}_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

async fn base() -> Db {
    db::connect(&dossier_jetable("db").join("solo.db")).await.unwrap()
}

#[tokio::test]
async fn la_maj_suit_le_projet_en_base_et_laisse_solo() {
    let db = base().await;
    let racine = dossier_jetable("projet");
    let chemin = racine.to_string_lossy().into_owned();
    let id = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Ancien nom".into(),
            chemin: chemin.clone(),
            type_projet: Some("web".into()),
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
    projets::generer_squelette(
        &InfosSquelette {
            nom: "Ancien nom".into(),
            chemin: chemin.clone(),
            type_projet: Some("web".into()),
            description: None,
            commandes: vec![],
        },
        None,
    )
    .unwrap();
    let fiche = std::fs::read_to_string(racine.join(".solo/fiche.md")).unwrap();

    // Le projet a été renommé depuis sa création.
    projets::modifier_projet(
        &db,
        id,
        &ModifProjet { nom: Some("Nouveau nom".into()), ..Default::default() },
    )
    .await
    .unwrap();

    let plan = projets::comparer_gabarits_projet(&db, id).await.unwrap();
    let claude_md = plan.iter().find(|f| f.chemin == "CLAUDE.md").unwrap();
    assert_eq!(claude_md.etat, EtatGabarit::Remplace, "le nom a changé en base");

    projets::mettre_a_jour_gabarits_projet(&db, id).await.unwrap();

    let md = std::fs::read_to_string(racine.join(".claude/CLAUDE.md")).unwrap();
    assert!(md.contains("Nouveau nom"), "{md}");
    let note =
        std::fs::read_to_string(racine.join(".claude").join(projets::NOTE_MISE_A_JOUR)).unwrap();
    // `AAAA-MM-JJ HH:MM`, lue au magasin.
    let date = note.lines().next().unwrap().rsplit("— ").next().unwrap();
    assert_eq!(date.len(), 16, "{date}");
    assert!(date.as_bytes()[4] == b'-' && date.as_bytes()[10] == b' ', "{date}");
    assert_eq!(std::fs::read_to_string(racine.join(".solo/fiche.md")).unwrap(), fiche);
}
