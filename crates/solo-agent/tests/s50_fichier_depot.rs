//! Test de session **S50** — phase D, tâche `archi-fichier-depot`.
//!
//! « Faire atterrir tout fichier confié dans les **ressources du projet** — un
//! emplacement déjà prévu par le contrat — et le pousser vers son **dépôt**, qui
//! devient sa référence en ligne. Le projet en devient propriétaire, donc la
//! règle « **par référence, jamais par copie** » s'applique de nouveau sans
//! exception. Le modèle ne connaît qu'**un seul état** d'un asset. Un envoi
//! depuis un appareil sans dépôt passe par l'agent qui possède le projet ; un
//! projet sans dépôt se replie sur un magasin local. »
//!
//! Quatre promesses, quatre groupes de tests — et la première est celle que le
//! projet s'était faite le premier jour, puis avait contournée une fois.

use solo_agent::assets::{self, Confie};
use solo_agent::capacites::Capacites;
use solo_core::asset;
use solo_core::db::{self, Db};
use solo_core::deport::{self, NouvelAgent};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s50_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

/// Un vrai projet, sur un vrai dossier — l'atterrissage touche le disque.
async fn projet(db: &Db) -> (i64, std::path::PathBuf) {
    let racine = std::env::temp_dir().join(format!(
        "solo_s50_projet_{}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&racine).unwrap();
    let p = projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Assets".into(),
            chemin: racine.to_string_lossy().to_string(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap();
    (p.id, racine)
}

/// Un fichier à confier, quelque part hors du projet.
fn fichier(contenu: &[u8], nom: &str) -> std::path::PathBuf {
    let dossier = std::env::temp_dir().join(format!(
        "solo_s50_src_{}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let chemin = dossier.join(nom);
    std::fs::write(&chemin, contenu).unwrap();
    chemin
}

// ── Par référence, jamais par copie ─────────────────────────────────────────

/// **La promesse du premier jour.** La base décrit le fichier ; elle ne le
/// contient pas. Aucune colonne ne porte d'octets, et le module n'en écrit
/// aucun.
#[tokio::test]
async fn la_base_decrit_le_fichier_elle_ne_le_contient_pas() {
    let db = base().await;
    let (p, _racine) = projet(&db).await;
    let source = fichier(b"des octets qui ne doivent pas entrer en base", "maquette.png");

    let Confie::Atterri { asset, .. } = assets::confier(
        &db,
        &Capacites::machine(),
        p,
        &source.to_string_lossy(),
        None,
        None,
    )
    .await
    .unwrap() else {
        panic!("un agent avec disque fait atterrir");
    };

    assert_eq!(asset.nom, "maquette.png");
    assert_eq!(asset.taille, 44);
    assert!(!asset.empreinte.is_empty(), "de quoi constater un changement");

    // Ni la table ni la structure d'entrée ne portent d'octets.
    let coeur = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../solo-core");
    let schema = std::fs::read_to_string(coeur.join("migrations/0033_asset.sql")).unwrap();
    let colonnes: String = schema
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    for interdite in ["contenu", "donnees", "octets", "base64", "BLOB"] {
        assert!(
            !colonnes.contains(interdite),
            "« {interdite} » ferait de la base une copie du fichier"
        );
    }
    let module = std::fs::read_to_string(coeur.join("src/asset.rs")).unwrap();
    let entree = module
        .split("pub struct NouvelAsset")
        .nth(1)
        .expect("la structure d'entrée doit exister")
        .split("\n}")
        .next()
        .unwrap();
    assert!(
        !entree.contains("contenu"),
        "confier un fichier ne doit pas pouvoir passer ses octets"
    );
    db.close().await;
}

/// L'emplacement vient du **contrat**, pas d'une chaîne recopiée par chaque
/// client : tous rangent au même endroit parce qu'ils posent la même question.
#[tokio::test]
async fn le_fichier_atterrit_a_l_emplacement_du_contrat() {
    let db = base().await;
    let (p, racine) = projet(&db).await;
    let source = fichier(b"png", "schema.png");

    let Confie::Atterri { asset, .. } =
        assets::confier(&db, &Capacites::machine(), p, &source.to_string_lossy(), None, None)
            .await
            .unwrap()
    else {
        panic!("attendu un atterrissage");
    };

    assert_eq!(asset.chemin, ".solo/assets/schema.png");
    assert!(
        racine.join(".solo/assets/schema.png").exists(),
        "le fichier doit être réellement là"
    );
    assert_eq!(
        std::fs::read(racine.join(".solo/assets/schema.png")).unwrap(),
        b"png"
    );
    db.close().await;
}

/// Un nom ne peut pas désigner un emplacement hors des ressources du projet.
/// Ce n'est pas de la méfiance : un `..` se glisse tout seul quand le nom vient
/// d'une source automatique.
#[tokio::test]
async fn un_nom_ne_peut_pas_sortir_des_ressources_du_projet() {
    let db = base().await;
    let (p, racine) = projet(&db).await;
    let source = fichier(b"x", "innocent.txt");

    let Confie::Atterri { asset, .. } = assets::confier(
        &db,
        &Capacites::machine(),
        p,
        &source.to_string_lossy(),
        Some("../../ailleurs.txt"),
        None,
    )
    .await
    .unwrap() else {
        panic!("attendu un atterrissage");
    };

    assert!(asset.chemin.starts_with(".solo/assets/"), "{}", asset.chemin);
    assert!(!asset.chemin.contains(".."), "{}", asset.chemin);
    assert!(!racine.parent().unwrap().join("ailleurs.txt").exists());
    db.close().await;
}

// ── Un seul état ────────────────────────────────────────────────────────────

/// « Le modèle ne connaît qu'**un seul état** d'un asset. » Reconfier le même
/// nom met à jour la description ; il ne crée pas de seconde ligne, et l'identité
/// de la première survit.
#[tokio::test]
async fn un_asset_n_a_qu_un_seul_etat() {
    let db = base().await;
    let (p, _racine) = projet(&db).await;

    let premier = fichier(b"v1", "maquette.png");
    let Confie::Atterri { asset: a1, .. } =
        assets::confier(&db, &Capacites::machine(), p, &premier.to_string_lossy(), None, None)
            .await
            .unwrap()
    else {
        panic!()
    };

    let second = fichier(b"version deux", "maquette.png");
    let Confie::Atterri { asset: a2, .. } =
        assets::confier(&db, &Capacites::machine(), p, &second.to_string_lossy(), None, None)
            .await
            .unwrap()
    else {
        panic!()
    };

    assert_eq!(asset::lister(&db, p).await.unwrap().len(), 1, "une ligne, pas deux");
    assert_eq!(a1.uid, a2.uid, "l'identité survit au remplacement");
    assert_eq!(a2.taille, 12);
    assert_ne!(a1.empreinte, a2.empreinte, "le changement se constate");
    db.close().await;
}

// ── Le repli local, dit plutôt que tu ───────────────────────────────────────

/// « Un projet sans dépôt se replie sur un magasin local. » Le repli est
/// légitime — à condition d'être **dit**. Un fichier qu'on croit sauvegardé et
/// qui ne l'est pas est pire qu'un fichier qu'on sait seul sur une machine.
#[tokio::test]
async fn un_projet_sans_depot_le_dit() {
    let db = base().await;
    let (p, _racine) = projet(&db).await;
    let source = fichier(b"x", "note.md");

    let Confie::Atterri {
        asset,
        depot_present,
    } = assets::confier(&db, &Capacites::machine(), p, &source.to_string_lossy(), None, None)
        .await
        .unwrap()
    else {
        panic!()
    };

    assert!(!depot_present);
    assert_eq!(asset.etat, asset::LOCAL);
    assert!(asset.parce_que.contains("n'a pas de dépôt"), "{}", asset.parce_que);
    assert!(
        asset.parce_que.contains("rien ne le sauvegardera"),
        "le fait doit être dit sans détour : {}",
        asset.parce_que
    );

    // Et la liste « ce qui n'est nulle part ailleurs » le contient.
    assert_eq!(asset::seulement_locaux(&db, Some(p)).await.unwrap().len(), 1);
    db.close().await;
}

/// Pousser sans dépôt n'est pas un échec : c'est un fait, et il est rendu comme
/// tel — sans commande à jouer.
#[tokio::test]
async fn pousser_sans_depot_est_un_fait_pas_un_echec() {
    let db = base().await;
    let (p, _racine) = projet(&db).await;
    let source = fichier(b"x", "note.md");
    let Confie::Atterri { asset, .. } =
        assets::confier(&db, &Capacites::machine(), p, &source.to_string_lossy(), None, None)
            .await
            .unwrap()
    else {
        panic!()
    };

    let poussee = assets::pousser(&db, p, asset.id, true).await.unwrap();
    assert!(!poussee.fait);
    assert!(poussee.commandes.is_empty(), "il n'y a nulle part où pousser");
    assert!(poussee.parce_que.contains("pas de dépôt"), "{}", poussee.parce_que);
    db.close().await;
}

// ── Pousser se confirme ─────────────────────────────────────────────────────

/// Pousser est tourné vers l'extérieur : ce qui part est visible par tous ceux
/// qui ont accès au dépôt, et ne se reprend pas vraiment. Sans confirmation, on
/// rend la liste de ce qui serait fait — même forme que S26, même raison
/// (`security.md` §6).
#[tokio::test]
async fn pousser_sans_confirmation_ne_pousse_rien() {
    let db = base().await;
    let (p, racine) = projet(&db).await;
    // Un « dépôt » : la présence de `.git` suffit à ce test, qui ne joue aucune
    // commande git.
    std::fs::create_dir_all(racine.join(".git")).unwrap();
    let source = fichier(b"x", "maquette.png");
    let Confie::Atterri { asset, .. } =
        assets::confier(&db, &Capacites::machine(), p, &source.to_string_lossy(), None, None)
            .await
            .unwrap()
    else {
        panic!()
    };

    let apercu = assets::pousser(&db, p, asset.id, false).await.unwrap();
    assert!(!apercu.fait, "rien ne doit partir sans confirmation");
    assert_eq!(apercu.commandes.len(), 3, "mais on dit ce qui serait fait");
    assert!(apercu.commandes[2].contains("git push"));
    assert!(apercu.parce_que.contains("ne se reprend pas"), "{}", apercu.parce_que);

    // L'état n'a pas bougé : il n'est toujours qu'ici.
    let apres = asset::obtenir(&db, p, &asset.chemin).await.unwrap().unwrap();
    assert_eq!(apres.etat, asset::LOCAL);
    db.close().await;
}

// ── L'appareil sans disque ──────────────────────────────────────────────────

/// « Un envoi depuis un appareil sans dépôt passe par l'agent qui possède le
/// projet. » C'est la troisième issue de S48, réutilisée telle quelle : sans la
/// capacité `disque`, l'atterrissage est **déporté** au lieu d'échouer.
#[tokio::test]
async fn un_appareil_sans_disque_deporte_au_lieu_d_echouer() {
    let db = base().await;
    let (p, _racine) = projet(&db).await;
    deport::declarer_agent(
        &db,
        &NouvelAgent {
            uid: "poste-1".into(),
            nom: "Poste du dev".into(),
            deploiement: "machine".into(),
            capacites: vec!["disque".into(), "runner".into()],
        },
    )
    .await
    .unwrap();
    let source = fichier(b"x", "maquette.png");

    let sortie = assets::confier(
        &db,
        &Capacites::en_ligne(),
        p,
        &source.to_string_lossy(),
        None,
        None,
    )
    .await
    .unwrap();
    let Confie::Deportee(action) = sortie else {
        panic!("attendu un déport, obtenu {sortie:?}");
    };
    assert_eq!(action.capacite, "disque");
    assert_eq!(action.agent.as_deref(), Some("poste-1"));
    db.close().await;
}

/// Sans aucun agent capable, on masque — et c'est l'exception (S48).
#[tokio::test]
async fn sans_agent_capable_on_masque() {
    let db = base().await;
    let (p, _racine) = projet(&db).await;
    let source = fichier(b"x", "maquette.png");

    let sortie = assets::confier(
        &db,
        &Capacites::en_ligne(),
        p,
        &source.to_string_lossy(),
        None,
        None,
    )
    .await
    .unwrap();
    assert!(
        matches!(sortie, Confie::Masquee { .. }),
        "attendu un masquage, obtenu {sortie:?}"
    );
    db.close().await;
}

/// La référence d'un fichier confié **voyage** (S41) : c'est de la connaissance.
/// Le fichier, lui, voyage par le dépôt — pas par le canal de synchronisation.
#[test]
fn la_reference_voyage_mais_pas_les_octets() {
    assert_eq!(
        solo_core::extraction::nature("asset"),
        Some(solo_core::extraction::Nature::Durable)
    );
    assert_eq!(
        solo_core::extraction::nature("media"),
        Some(solo_core::extraction::Nature::Binaire),
        "l'ancienne voie reste binaire, et ne circule pas"
    );
}
