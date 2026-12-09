//! Test de session **S51** — phase D, tâche `archi-fichier-demande`.
//!
//! « Traiter un fichier utile ici comme un **ingrédient absent mais résolvable**
//! : l'arbitrage le récupère depuis le dépôt ou depuis un agent qui l'a, et le
//! garde. S'il reste introuvable, il demeure **descriptible** — nom, type,
//! taille, provenance — parce que la connaissance n'a jamais contenu le binaire
//! lui-même. Les solutions proposées sont **les fournisseurs déjà déclarés** :
//! ré-envoyer, chercher ailleurs, ou renoncer. »
//!
//! La phrase qui porte la session est la deuxième. Ailleurs, un fichier
//! manquant est un trou : plus de miniature, plus de nom, plus rien. Ici, la
//! connaissance n'a jamais contenu le binaire — donc son absence n'enlève
//! **rien** à ce qu'on en sait. C'est un bénéfice inattendu de la règle « par
//! référence » (S50), et il se teste.

use solo_agent::assets::{self, Confie, Recuperation};
use solo_agent::capacites::Capacites;
use solo_core::asset::{self, EtatAsset};
use solo_core::db::{self, Db};
use solo_core::deport::{self, NouvelAgent};
use solo_core::fournisseur::Moment;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s51_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> (i64, std::path::PathBuf) {
    let racine = std::env::temp_dir().join(format!(
        "solo_s51_projet_{}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&racine).unwrap();
    let p = projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Fichiers".into(),
            chemin: racine.to_string_lossy().to_string(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap();
    (p.id, racine)
}

/// Confie un fichier, puis le fait disparaître du disque — le cas de la tâche.
async fn asset_absent(db: &Db, projet_id: i64, racine: &std::path::Path) -> asset::Asset {
    let dossier = std::env::temp_dir().join(format!(
        "solo_s51_src_{}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let source = dossier.join("maquette.png");
    std::fs::write(&source, b"des octets qui vont disparaitre").unwrap();

    let Confie::Atterri { asset, .. } = assets::confier(
        db,
        &Capacites::machine(),
        projet_id,
        &source.to_string_lossy(),
        None,
        None,
    )
    .await
    .unwrap() else {
        panic!("attendu un atterrissage");
    };
    std::fs::remove_file(racine.join(&asset.chemin)).unwrap();
    asset
}

// ── Il demeure descriptible ─────────────────────────────────────────────────

/// **Le test qui porte la session.** Le fichier a disparu ; ce qu'on en sait,
/// non. Nom, type, taille, empreinte, provenance : tout est encore là, parce
/// que la connaissance n'a jamais contenu le binaire.
#[tokio::test]
async fn un_fichier_disparu_reste_entierement_descriptible() {
    let db = base().await;
    let (p, racine) = projet(&db).await;
    let avant = asset_absent(&db, p, &racine).await;

    assert!(!racine.join(&avant.chemin).exists(), "les octets ont bien disparu");

    let apres = asset::obtenir(&db, p, &avant.chemin).await.unwrap().unwrap();
    assert_eq!(apres.nom, "maquette.png");
    assert_eq!(apres.type_mime, "image/png");
    assert_eq!(apres.taille, 31);
    assert_eq!(apres.empreinte, avant.empreinte);
    assert_eq!(apres.source, avant.source);
    assert_eq!(apres.uid, avant.uid, "et c'est toujours le même fichier");
    db.close().await;
}

// ── Absent mais résolvable ──────────────────────────────────────────────────

/// Poussé au dépôt, le fichier est **absent-résolvable** : une voie que la
/// machine sait suivre existe.
#[tokio::test]
async fn pousse_au_depot_il_est_absent_mais_resolvable() {
    let db = base().await;
    let (p, racine) = projet(&db).await;
    let a = asset_absent(&db, p, &racine).await;
    let a = asset::noter_etat(&db, a.id, asset::AU_DEPOT, "poussé").await.unwrap();

    // En exécution, on n'interrompt pas : la voie que la machine sait suivre
    // passe devant (S19).
    let solutions = asset::solutions(&db, &a, Moment::Execution).await.unwrap();
    assert_eq!(asset::etat(false, &solutions), EtatAsset::AbsentResolvable);
    assert_eq!(solutions[0].cible.as_deref(), Some("depot"));
    assert!(solutions[0].parce_que.contains("référence en ligne"));
    db.close().await;
}

/// Sans dépôt ni agent, la seule voie est de **redemander** — et redemander
/// n'est pas une résolution : c'est un aveu. L'état le dit
/// (`absent-non-resolvable`, vocabulaire de S31).
#[tokio::test]
async fn sans_depot_ni_agent_il_reste_a_redemander() {
    let db = base().await;
    let (p, racine) = projet(&db).await;
    let a = asset_absent(&db, p, &racine).await;

    let solutions = asset::solutions(&db, &a, Moment::Repos).await.unwrap();
    assert_eq!(solutions.len(), 1);
    assert_eq!(solutions[0].genre, "question");
    assert_eq!(asset::etat(false, &solutions), EtatAsset::AbsentNonResolvable);
    assert!(
        solutions[0].parce_que.contains("dérange quelqu'un"),
        "{}",
        solutions[0].parce_que
    );
    db.close().await;
}

/// Un agent qui a un disque **peut** l'avoir : la voie est proposée, jamais
/// promise — rien ici ne sait ce qu'il a.
#[tokio::test]
async fn un_agent_qui_a_un_disque_est_une_voie_proposee_pas_promise() {
    let db = base().await;
    let (p, racine) = projet(&db).await;
    let a = asset_absent(&db, p, &racine).await;
    deport::declarer_agent(
        &db,
        &NouvelAgent {
            uid: "poste-1".into(),
            nom: "Poste du dev".into(),
            deploiement: "machine".into(),
            capacites: vec!["disque".into()],
        },
    )
    .await
    .unwrap();

    let solutions = asset::solutions(&db, &a, Moment::Repos).await.unwrap();
    let voie = solutions
        .iter()
        .find(|s| s.cible.as_deref() == Some("poste-1"))
        .expect("l'agent doit être proposé");
    assert!(voie.parce_que.contains("peut s'y trouver"), "{}", voie.parce_que);
    assert!(voie.parce_que.contains("rien n'est promis"), "{}", voie.parce_que);
    assert_eq!(asset::etat(false, &solutions), EtatAsset::AbsentResolvable);
    db.close().await;
}

// ── Les fournisseurs déjà déclarés, et leur ordre ───────────────────────────

/// « Les solutions proposées sont **les fournisseurs déjà déclarés** » : les
/// genres viennent du vocabulaire de S17, pas d'un routage inventé pour les
/// fichiers.
#[tokio::test]
async fn les_genres_viennent_du_vocabulaire_deja_declare() {
    let db = base().await;
    let (p, racine) = projet(&db).await;
    let a = asset_absent(&db, p, &racine).await;
    let a = asset::noter_etat(&db, a.id, asset::AU_DEPOT, "poussé").await.unwrap();

    let connus = solo_core::registre::codes(&db, solo_core::fournisseur::REGISTRE_GENRE)
        .await
        .unwrap();
    for s in asset::solutions(&db, &a, Moment::Repos).await.unwrap() {
        assert!(
            connus.contains(&s.genre),
            "« {} » n'est pas un genre déclaré : {connus:?}",
            s.genre
        );
    }
    db.close().await;
}

/// L'ordre suit **la même règle qu'ailleurs** (S19), et elle vit en un seul
/// exemplaire (`fournisseur::ordre_couts`) : au repos on épargne la machine, en
/// exécution on épargne l'attention — donc la question recule.
#[tokio::test]
async fn l_ordre_s_inverse_selon_le_moment_comme_partout() {
    let db = base().await;
    let (p, racine) = projet(&db).await;
    let a = asset_absent(&db, p, &racine).await;
    let a = asset::noter_etat(&db, a.id, asset::AU_DEPOT, "poussé").await.unwrap();

    let repos = asset::solutions(&db, &a, Moment::Repos).await.unwrap();
    assert_eq!(repos[0].genre, "question", "au repos, demander ne coûte presque rien");

    let execution = asset::solutions(&db, &a, Moment::Execution).await.unwrap();
    assert_eq!(
        execution[0].cible.as_deref(),
        Some("depot"),
        "en exécution, on n'interrompt pas"
    );
    assert_eq!(execution.last().unwrap().genre, "question");
    db.close().await;
}

// ── La récupération elle-même ───────────────────────────────────────────────

/// Un fichier présent n'est pas récupéré : on ne repaie pas ce qu'on a déjà.
#[tokio::test]
async fn un_fichier_present_n_est_pas_recupere() {
    let db = base().await;
    let (p, _racine) = projet(&db).await;
    let dossier = std::env::temp_dir().join(format!(
        "solo_s51_ok_{}",
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let source = dossier.join("schema.pdf");
    std::fs::write(&source, b"pdf").unwrap();
    let Confie::Atterri { asset, .. } =
        assets::confier(&db, &Capacites::machine(), p, &source.to_string_lossy(), None, None)
            .await
            .unwrap()
    else {
        panic!()
    };

    let r = assets::recuperer(&db, p, asset.id, Moment::Repos).await.unwrap();
    assert!(matches!(r, Recuperation::DejaLa { .. }), "{r:?}");
    db.close().await;
}

/// **Rien n'est promis.** La voie du dépôt est *tentée* ; si le fichier n'est
/// pas là après, on passe à la suivante au lieu de déclarer une reprise qui
/// n'a pas eu lieu.
#[tokio::test]
async fn une_voie_qui_echoue_ne_se_declare_pas_reussie() {
    let db = base().await;
    let (p, racine) = projet(&db).await;
    // Un faux dépôt : `git checkout` n'y rendra rien.
    std::fs::create_dir_all(racine.join(".git")).unwrap();
    let a = asset_absent(&db, p, &racine).await;
    let a = asset::noter_etat(&db, a.id, asset::AU_DEPOT, "poussé").await.unwrap();

    let r = assets::recuperer(&db, p, a.id, Moment::Execution).await.unwrap();
    let Recuperation::ADemander { asset, etat, solutions } = r else {
        panic!("le dépôt n'a rien rendu : attendu « à demander », obtenu {r:?}");
    };
    assert_eq!(asset.nom, "maquette.png", "et il est toujours décrit");
    assert_eq!(etat, EtatAsset::AbsentResolvable);
    assert!(!solutions.is_empty());
    db.close().await;
}

/// Un agent capable fait partir la demande **en file** (S48), sans rien
/// promettre non plus.
#[tokio::test]
async fn chercher_ailleurs_passe_par_la_file_de_deport() {
    let db = base().await;
    let (p, racine) = projet(&db).await;
    let a = asset_absent(&db, p, &racine).await;
    deport::declarer_agent(
        &db,
        &NouvelAgent {
            uid: "poste-1".into(),
            nom: "Poste du dev".into(),
            deploiement: "machine".into(),
            capacites: vec!["disque".into()],
        },
    )
    .await
    .unwrap();

    let r = assets::recuperer(&db, p, a.id, Moment::Execution).await.unwrap();
    let Recuperation::Deportee { action, asset } = r else {
        panic!("attendu un déport, obtenu {r:?}");
    };
    assert_eq!(action.capacite, "disque");
    assert!(action.recette.contains("maquette.png"), "{}", action.recette);
    assert_eq!(asset.nom, "maquette.png");
    db.close().await;
}
