//! Test de session **S53** — phase D, tâche `archi-extraction-utile`.
//!
//! « Proposer, après analyse, de ne garder d'un lot que ce qui sert. Le contexte
//! ne transportant pas de binaire, l'analyse passe par une **instruction
//! fabriquée que la personne porte elle-même**. **L'action est proposée**, et
//! **l'original est conservé jusqu'à validation** : sous un modèle sans
//! historique d'asset, remplacer sans garde-fou transformerait un gain de place
//! en perte définitive. »
//!
//! Le garde-fou est le sujet. Tout le reste — l'instruction, la lecture de la
//! réponse, la proposition — n'existe que pour qu'il y ait quelque chose à
//! valider.

use solo_agent::assets::{self, Confie};
use solo_agent::capacites::Capacites;
use solo_core::asset;
use solo_core::db::{self, Db};
use solo_core::elagage;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s53_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

/// Un projet avec trois fichiers confiés, réellement sur le disque.
async fn terrain(db: &Db) -> (i64, std::path::PathBuf) {
    let racine = std::env::temp_dir().join(format!(
        "solo_s53_projet_{}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&racine).unwrap();
    let p = projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Élagage".into(),
            chemin: racine.to_string_lossy().to_string(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;

    let source = std::env::temp_dir().join(format!(
        "solo_s53_src_{}",
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&source).unwrap();
    for nom in ["accueil.png", "detail.png", "brouillon.png"] {
        let f = source.join(nom);
        std::fs::write(&f, nom.as_bytes()).unwrap();
        let Confie::Atterri { .. } =
            assets::confier(db, &Capacites::machine(), p, &f.to_string_lossy(), None, None)
                .await
                .unwrap()
        else {
            panic!()
        };
    }
    (p, racine)
}

// ── L'analyse est portée, pas faite ici ─────────────────────────────────────

/// Solo ne regarde pas les images — la connaissance ne contient pas les octets
/// (S50). Il **assemble une instruction**, avec le format de retour dedans, et
/// la personne la porte.
#[tokio::test]
async fn l_instruction_decrit_sans_joindre_les_octets() {
    let db = base().await;
    let (p, _racine) = terrain(&db).await;

    let texte = elagage::instruction(&db, p).await.unwrap();
    assert!(texte.contains("accueil.png"), "{texte}");
    assert!(texte.contains("brouillon.png"));
    assert!(texte.contains("image/png"), "le type est ce que Solo sait");
    assert!(
        texte.contains("ne sont pas joints"),
        "l'instruction doit dire pourquoi : {texte}"
    );
    // Le format de retour est dans l'instruction, comme en S22.
    assert!(texte.contains("garder = "), "{texte}");
    assert!(
        texte.contains("Dans le doute, garde"),
        "le biais doit être du bon côté : {texte}"
    );
    db.close().await;
}

/// **Aucune heuristique.** Ni « les fichiers de plus de trois mois », ni « les
/// doublons de nom » : la première heuristique écrite serait celle qui supprime
/// la bonne maquette.
#[test]
fn le_module_ne_devine_rien() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../solo-core/src/elagage.rs"),
    )
    .unwrap();
    let production: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//") && !l.trim_start().starts_with("///"))
        .collect::<Vec<_>>()
        .join("\n");
    for devinette in ["taille >", "cree_le <", "doublon", "plus ancien", "similaire"] {
        assert!(
            !production.contains(devinette),
            "« {devinette} » serait une heuristique — et c'est elle qui supprimerait la \
             bonne maquette"
        );
    }
}

// ── L'original est conservé jusqu'à validation ──────────────────────────────

/// **Le test qui porte la session.** Proposer ne retire **rien** : les trois
/// fichiers sont encore là, et leurs références aussi.
#[tokio::test]
async fn proposer_ne_retire_rien() {
    let db = base().await;
    let (p, racine) = terrain(&db).await;

    let proposition = elagage::proposer(
        &db,
        p,
        "…",
        &["accueil.png".to_string(), "detail.png".to_string()],
    )
    .await
    .unwrap();

    assert_eq!(proposition.statut, elagage::PROPOSEE);
    assert_eq!(proposition.retenus().len(), 2);
    assert_eq!(proposition.ecartes().len(), 1);
    assert!(proposition.retires().is_empty(), "rien n'a encore été retiré");

    // Sur le disque comme en base, tout est encore là.
    assert_eq!(asset::lister(&db, p).await.unwrap().len(), 3);
    assert!(racine.join(".solo/assets/brouillon.png").exists());
    db.close().await;
}

/// **Et seulement là**, ce qui est écarté peut partir.
#[tokio::test]
async fn seule_la_validation_retire_quelque_chose() {
    let db = base().await;
    let (p, racine) = terrain(&db).await;
    let proposition = elagage::proposer(
        &db,
        p,
        "…",
        &["accueil.png".to_string(), "detail.png".to_string()],
    )
    .await
    .unwrap();

    let applique = assets::appliquer_elagage(&db, p, proposition.id, false)
        .await
        .unwrap();

    assert!(applique.elagage.validee());
    assert_eq!(applique.fichiers_retires.len(), 1);
    assert!(applique.parce_que.contains("ne revient pas"));

    assert!(!racine.join(".solo/assets/brouillon.png").exists());
    assert!(racine.join(".solo/assets/accueil.png").exists(), "les retenus restent");
    let restants = asset::lister(&db, p).await.unwrap();
    assert_eq!(restants.len(), 2);
    assert!(restants.iter().all(|a| a.nom != "brouillon.png"));
    db.close().await;
}

/// Refuser est une issue à part entière : la proposition est close, **rien n'est
/// retiré**, et elle reste consultable.
#[tokio::test]
async fn refuser_garde_tout_et_conserve_la_trace() {
    let db = base().await;
    let (p, racine) = terrain(&db).await;
    let proposition = elagage::proposer(&db, p, "…", &["accueil.png".to_string()])
        .await
        .unwrap();

    let applique = assets::appliquer_elagage(&db, p, proposition.id, true)
        .await
        .unwrap();
    assert_eq!(applique.elagage.statut, elagage::REFUSEE);
    assert!(applique.fichiers_retires.is_empty());
    assert!(applique.parce_que.contains("restés en place"));

    assert_eq!(asset::lister(&db, p).await.unwrap().len(), 3);
    assert!(racine.join(".solo/assets/brouillon.png").exists());
    // La trace reste : on saura qu'on a dit non, et quand.
    assert_eq!(elagage::lister(&db, p).await.unwrap().len(), 1);
    db.close().await;
}

/// Rejouer une proposition déjà tranchée est refusé : elle retirerait des
/// fichiers sur une décision qui date, et de nouveaux fichiers ont pu arriver
/// depuis.
#[tokio::test]
async fn une_proposition_ne_se_valide_qu_une_fois() {
    let db = base().await;
    let (p, _racine) = terrain(&db).await;
    let proposition = elagage::proposer(&db, p, "…", &["accueil.png".to_string()])
        .await
        .unwrap();
    assets::appliquer_elagage(&db, p, proposition.id, false)
        .await
        .unwrap();

    let erreur = assets::appliquer_elagage(&db, p, proposition.id, false)
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("déjà"), "{erreur}");
    assert!(erreur.contains("décision qui date"), "{erreur}");
    db.close().await;
}

// ── Le doute penche du bon côté ─────────────────────────────────────────────

/// Une réponse illisible ne fait rien garder de moins **sans qu'on le voie** :
/// la proposition écarte tout, ce qui est visible, discutable — et refusable.
/// C'est l'inverse d'un silence qui supprime.
#[tokio::test]
async fn une_reponse_illisible_produit_une_proposition_visible_pas_une_suppression() {
    let db = base().await;
    let (p, racine) = terrain(&db).await;

    let garder = elagage::lire_reponse("je ne sais pas trop, tout me semble utile");
    assert!(garder.is_empty());

    let proposition = elagage::proposer(&db, p, "…", &garder).await.unwrap();
    assert_eq!(proposition.ecartes().len(), 3, "tout est proposé au retrait…");
    // …et tout est encore là. C'est à quelqu'un de dire non.
    assert!(racine.join(".solo/assets/accueil.png").exists());
    assert_eq!(asset::lister(&db, p).await.unwrap().len(), 3);
    db.close().await;
}

/// La décision d'élagage **voyage** (S41) : c'est un choix humain, pas un calcul
/// refaisable ailleurs.
#[test]
fn la_decision_voyage() {
    assert_eq!(
        solo_core::extraction::nature("elagage"),
        Some(solo_core::extraction::Nature::Durable)
    );
}
