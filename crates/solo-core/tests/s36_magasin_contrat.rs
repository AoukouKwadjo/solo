//! Test de session **S36** — phase D, tâche `archi-magasin-contrat`.
//!
//! « Extraire du magasin le strict nécessaire — porter, retrouver filtré, tenir
//! un journal — et n'exiger que cela, afin que **quatre implémentations**
//! puissent le satisfaire. […] Si une couche supérieure sait à quel moteur elle
//! parle, l'extraction a échoué. **Le test est simple — remplacer un magasin par
//! un autre ne doit rien changer au-dessus.** »
//!
//! Ce fichier prend cette phrase au pied de la lettre : **un seul corps de
//! test**, exécuté contre deux magasins qui n'ont rien en commun — SQLite d'un
//! côté, un `Vec` protégé par un mutex de l'autre. Si l'un passe et l'autre non,
//! le contrat fuit.

use solo_core::db::{self, Db};
use solo_core::magasin::{
    ElementCanonique, FiltreElements, Magasin, MagasinMemoire, MagasinSqlite, ELEMENT_PORTE,
};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s36_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

fn element(uid: &str, projet_uid: &str, type_code: &str, valeur: &str) -> ElementCanonique {
    ElementCanonique {
        uid: uid.into(),
        projet_uid: projet_uid.into(),
        type_code: type_code.into(),
        cle: Some(format!("cle-{uid}")),
        valeur: valeur.into(),
        source: "test".into(),
    }
}

/// **Le corps unique.** Tout ce que le contrat promet, et rien qui suppose un
/// moteur : ni jointure, ni transaction, ni horloge.
async fn le_contrat_tient(magasin: &dyn Magasin, projet_uid: &str) {
    // ── porter ──────────────────────────────────────────────────────────────
    let n = magasin
        .porter(&[
            element("uid-a", projet_uid, "note", "\"un\""),
            element("uid-b", projet_uid, "action", "\"deux\""),
        ])
        .await
        .unwrap();
    assert_eq!(n, 2);

    // ── retrouver, filtré par le magasin lui-même ───────────────────────────
    let tout = magasin
        .retrouver(&FiltreElements {
            projet_uid: Some(projet_uid.into()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(tout.len(), 2);

    let notes = magasin
        .retrouver(&FiltreElements {
            type_code: Some("note".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].uid, "uid-a");
    assert_eq!(notes[0].valeur, "\"un\"");
    assert_eq!(notes[0].cle.as_deref(), Some("cle-uid-a"));

    let par_cle = magasin
        .retrouver(&FiltreElements {
            cle: Some("cle-uid-b".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(par_cle.len(), 1);
    assert_eq!(par_cle[0].type_code, "action");

    let borne = magasin
        .retrouver(&FiltreElements {
            limite: Some(1),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(borne.len(), 1);

    // ── porter à nouveau le même uid : remplacement, pas doublon ────────────
    magasin
        .porter(&[element("uid-a", projet_uid, "note", "\"corrigé\"")])
        .await
        .unwrap();
    let notes = magasin
        .retrouver(&FiltreElements {
            type_code: Some("note".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(notes.len(), 1, "un uid déjà porté est remplacé");
    assert_eq!(notes[0].valeur, "\"corrigé\"");

    // ── journal : trois transitions, dans l'ordre ───────────────────────────
    let journal = magasin.journal(None).await.unwrap();
    assert_eq!(journal.len(), 3, "deux entrées puis un remplacement");
    assert!(journal.iter().all(|t| t.quoi == ELEMENT_PORTE));
    assert_eq!(journal[2].sujet, "uid-a");

    // Les rangs croissent **strictement** : c'est ce qui permet de reprendre.
    for paire in journal.windows(2) {
        assert!(paire[1].rang > paire[0].rang, "les rangs doivent croître");
    }

    // ── « ce qui a changé depuis » : la reprise sans horloge ────────────────
    let depuis_premier = magasin.journal(Some(journal[0].rang)).await.unwrap();
    assert_eq!(depuis_premier.len(), 2);
    let apres_tout = magasin.journal(Some(journal[2].rang)).await.unwrap();
    assert!(apres_tout.is_empty(), "rien de neuf après le dernier rang");
}

// ── Le même corps, deux moteurs ─────────────────────────────────────────────

#[tokio::test]
async fn le_contrat_tient_sur_le_magasin_du_poste() {
    let db = base().await;
    let projet = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Magasin".into(),
            chemin: "/tmp/s36-sqlite".into(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap();

    let magasin = MagasinSqlite::nouveau(&db);
    le_contrat_tient(&magasin, &projet.uid).await;
    db.close().await;
}

#[tokio::test]
async fn le_contrat_tient_sur_un_magasin_sans_base() {
    // Ni fichier, ni jointure, ni transaction — la maquette du magasin d'un
    // navigateur, et le plus pauvre qu'on ait à satisfaire.
    let magasin = MagasinMemoire::nouveau();
    le_contrat_tient(&magasin, "uid-projet-imaginaire").await;
}

// ── Ce que le contrat n'exige pas ───────────────────────────────────────────

/// Un magasin qui n'a **aucun projet** en base sert quand même : le contrat ne
/// parle que d'`uid`, jamais d'identifiants locaux ni de clés étrangères.
/// C'est ce qui laisse la porte ouverte au relais réseau et au navigateur.
#[tokio::test]
async fn le_contrat_ne_suppose_aucun_identifiant_local() {
    let magasin = MagasinMemoire::nouveau();
    magasin
        .porter(&[element("uid-x", "projet-jamais-cree", "note", "\"x\"")])
        .await
        .unwrap();
    assert_eq!(magasin.retrouver(&FiltreElements::default()).await.unwrap().len(), 1);
}

/// Le contrat se manipule derrière un `dyn` : une couche supérieure peut donc
/// tenir un magasin **sans savoir lequel**. Sans cette propriété, remplacer un
/// magasin demanderait de recompiler ce qui est au-dessus.
#[tokio::test]
async fn un_magasin_se_passe_de_main_en_main_sans_etre_nomme() {
    async fn combien(magasin: &dyn Magasin) -> usize {
        magasin.retrouver(&FiltreElements::default()).await.unwrap().len()
    }

    let memoire = MagasinMemoire::nouveau();
    memoire
        .porter(&[element("uid-y", "p", "note", "\"y\"")])
        .await
        .unwrap();

    let db = base().await;
    let sqlite = MagasinSqlite::nouveau(&db);

    // La même fonction, deux moteurs, aucun nom de moteur dans sa signature.
    assert_eq!(combien(&memoire).await, 1);
    assert_eq!(combien(&sqlite).await, 0);
    db.close().await;
}

/// **La garde du dénominateur commun.** Le contrat ne doit exiger que trois
/// verbes : en ajouter un fermerait la porte à un magasin pauvre, et c'est le
/// genre de décision qui se prend sans s'en apercevoir.
#[tokio::test]
async fn le_contrat_n_exige_que_trois_verbes() {
    let manifeste = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(manifeste.join("src/magasin.rs")).unwrap();

    let bloc = source
        .split("pub trait Magasin")
        .nth(1)
        .expect("le trait doit exister")
        .split("\n}")
        .next()
        .unwrap();
    let verbes = bloc.matches("fn ").count();
    assert_eq!(
        verbes, 3,
        "le contrat déclare {verbes} verbes : chaque exigence de plus ferme la \
         porte à un magasin pauvre"
    );
    for interdit in ["fn transaction", "fn joindre", "fn compter", "fn horloge"] {
        assert!(!bloc.contains(interdit), "le contrat exige « {interdit} »");
    }
}
