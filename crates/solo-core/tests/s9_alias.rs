//! Test de session **S9** — phase D, tâche d'idéation `archi-id-alias`.
//!
//! « Résoudre à l'entrée, en un seul endroit connu, les désignations lisibles
//! vers les identifiants internes. Les fichiers écrits à la main restent
//! inchangés, les relations continuent de se référencer par code. »
//!
//! Les trois membres de cette phrase sont trois tests : la résolution existe et
//! elle est **consultable** ; elle se fait **à l'entrée** ; et le fichier source
//! n'est **pas touché** — ce dernier point est le plus facile à perdre de vue,
//! parce qu'un adaptateur qui « normalise » un fichier au passage semble
//! toujours rendre service.

use serde_json::json;

use solo_core::alias;
use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::provenance::Provenance;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s9_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db, chemin: &str) -> i64 {
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Alias".into(),
            chemin: chemin.into(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn une_designation_lisible_se_resout_en_identite() {
    let db = base().await;
    let p = projet(&db, "/tmp/s9-resolution").await;

    projets::ingerer_element(
        &db,
        p,
        "action",
        Some("archi-id-alias"),
        &json!({ "corps": "cette tâche même" }),
        &Provenance::saisie(),
    )
    .await
    .unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    let uid = elements[0].uid.clone();

    let resolu = alias::resoudre(&db, p, "archi-id-alias").await.unwrap();
    assert_eq!(resolu.as_deref(), Some(uid.as_str()));
    db.close().await;
}

#[tokio::test]
async fn une_designation_inconnue_ne_resout_rien() {
    // Ne jamais inventer une identité : c'est exactement ce qui rendrait un
    // lien faux indétectable.
    let db = base().await;
    let p = projet(&db, "/tmp/s9-inconnue").await;
    assert_eq!(alias::resoudre(&db, p, "jamais-vu").await.unwrap(), None);
    db.close().await;
}

#[tokio::test]
async fn la_correspondance_est_consultable_de_l_exterieur() {
    // Le défaut de l'ancienne `HashMap` locale : personne ne pouvait la lire.
    // C'est ce qui rendait un code dupliqué ou orphelin indiagnosticable.
    let db = base().await;
    let p = projet(&db, "/tmp/s9-consultable").await;

    for code in ["un", "deux", "trois"] {
        projets::ingerer_element(
            &db,
            p,
            "note",
            Some(code),
            &json!({ "corps": code }),
            &Provenance::saisie(),
        )
        .await
        .unwrap();
    }

    let table = alias::table(&db, p).await.unwrap();
    assert_eq!(table.len(), 3);
    let liste = alias::lister(&db, p).await.unwrap();
    assert_eq!(
        liste.iter().map(|a| a.code.as_str()).collect::<Vec<_>>(),
        vec!["deux", "trois", "un"],
        "triées par code, pour être lisibles par un humain"
    );
    db.close().await;
}

#[tokio::test]
async fn re_ingerer_ne_change_pas_l_identite_visee() {
    // La désignation est un chemin d'accès, pas l'identité. Ré-ingérer met à
    // jour la valeur et laisse la correspondance pointer au même endroit.
    let db = base().await;
    let p = projet(&db, "/tmp/s9-stable").await;

    projets::ingerer_element(
        &db,
        p,
        "note",
        Some("stable"),
        &json!({ "corps": "v1" }),
        &Provenance::saisie(),
    )
    .await
    .unwrap();
    let avant = alias::resoudre(&db, p, "stable").await.unwrap().unwrap();

    projets::ingerer_element(
        &db,
        p,
        "note",
        Some("stable"),
        &json!({ "corps": "v2" }),
        &Provenance::saisie(),
    )
    .await
    .unwrap();
    let apres = alias::resoudre(&db, p, "stable").await.unwrap().unwrap();

    assert_eq!(avant, apres);
    db.close().await;
}

#[tokio::test]
async fn deux_projets_peuvent_employer_le_meme_mot() {
    // Une désignation ne vaut que dans son projet : `fiche` ne désigne pas la
    // même chose chez deux clients, et l'exiger serait une contrainte absurde.
    let db = base().await;
    let a = projet(&db, "/tmp/s9-a").await;
    let b = projet(&db, "/tmp/s9-b").await;

    for p in [a, b] {
        projets::ingerer_element(
            &db,
            p,
            "note",
            Some("commun"),
            &json!({ "corps": "x" }),
            &Provenance::saisie(),
        )
        .await
        .unwrap();
    }

    let ra = alias::resoudre(&db, a, "commun").await.unwrap().unwrap();
    let rb = alias::resoudre(&db, b, "commun").await.unwrap().unwrap();
    assert_ne!(ra, rb, "même mot, deux choses");
    db.close().await;
}

#[tokio::test]
async fn les_relations_continuent_de_se_referencer_par_code() {
    // Non-régression du contrat : les fichiers écrits à la main n'ont pas à
    // connaître les identités internes.
    let db = base().await;
    let dossier = std::env::temp_dir().join(format!("solo_s9_r_{}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    let sous = dossier.join(".solo").join("idee").join("how-how");
    std::fs::create_dir_all(&sous).unwrap();
    let fichier = sous.join("exemple.md");
    let contenu = "::: action\n---\ncode: tache-a\n---\nPremière.\n:::\n\
                   ::: action\n---\ncode: tache-b\n---\nSeconde.\n:::\n\
                   ::: relations\n---\nliens:\n  - de: tache-b\n    type: depend_de\n    vers: tache-a\n---\n:::\n";
    std::fs::write(&fichier, contenu).unwrap();
    let avant = std::fs::read_to_string(&fichier).unwrap();

    let p = projet(&db, &dossier.to_string_lossy()).await;
    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy())
        .await
        .unwrap();
    let n = projets::resoudre_relations(&db, p).await.unwrap();
    assert_eq!(n, 1, "le lien écrit par code doit être résolu");

    // Et le fichier écrit à la main n'a pas bougé d'un octet.
    assert_eq!(
        std::fs::read_to_string(&fichier).unwrap(),
        avant,
        "l'ingestion ne réécrit pas la source"
    );

    let _ = std::fs::remove_dir_all(&dossier);
    db.close().await;
}

#[tokio::test]
async fn supprimer_un_element_emporte_sa_designation() {
    // Sinon la table promettrait des résolutions vers le vide — un genre de
    // mensonge particulièrement pénible à diagnostiquer.
    let db = base().await;
    let p = projet(&db, "/tmp/s9-cascade").await;

    projets::ingerer_element(
        &db,
        p,
        "note",
        Some("ephemere"),
        &json!({ "corps": "x" }),
        &Provenance::saisie(),
    )
    .await
    .unwrap();
    assert!(alias::resoudre(&db, p, "ephemere").await.unwrap().is_some());

    sqlx::query("DELETE FROM element_connaissance WHERE projet_id = ?")
        .bind(p)
        .execute(&db)
        .await
        .unwrap();

    assert_eq!(alias::resoudre(&db, p, "ephemere").await.unwrap(), None);
    db.close().await;
}
