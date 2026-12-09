//! Test de session **S18** — phase D, tâche d'idéation `archi-registre-verbes`.
//!
//! « Fixer les primitives exécutables en vocabulaire fini, étendu seulement par
//! du code relu. Une déclaration compose des verbes, elle n'en invente jamais.
//! Sans cette frontière, une proposition ou une recette devient une **exécution
//! de code arbitraire déguisée en donnée**. »
//!
//! Deux propriétés sont vérifiées, et la première est une propriété de
//! **structure**, pas de comportement :
//!
//! 1. le vocabulaire n'est **pas** dans la base — aucune écriture ne peut
//!    l'étendre, contrairement à tous les autres vocabulaires du projet ;
//! 2. une déclaration qui nomme un verbe inconnu est refusée à l'écriture.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::recette::{self, Etape, Ingredient, NouvelleRecette};
use solo_core::verbe;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s18_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn vocabulaire(db: &Db) {
    for code in ["chemin-projet", "script-lancement"] {
        concept::declarer(
            db,
            &NouveauConcept {
                code: code.into(),
                libelle: None,
                description: None,
                ordre: 0,
            },
        )
        .await
        .unwrap();
    }
}

fn recette_avec(etapes: Vec<Etape>) -> NouvelleRecette {
    NouvelleRecette {
        code: "preparer-lancement".into(),
        libelle: None,
        description: None,
        produit: "script-lancement".into(),
        ingredients: vec![Ingredient {
            concept: "chemin-projet".into(),
            requis: true,
            ordre: 1,
        }],
        etapes,
        classe: "court".into(),
    }
}

fn etape(verbe: &str) -> Etape {
    Etape {
        verbe: verbe.into(),
        arguments: serde_json::json!({ "cible": "{{chemin-projet}}" }),
        ordre: 0,
    }
}

// ── 1. Le vocabulaire n'est pas de la donnée ────────────────────────────────

/// **La propriété structurelle de la session.** Tous les autres vocabulaires du
/// projet vivent dans `registre_entree`, qui s'écrit à chaud par une commande de
/// l'agent. Celui-ci n'y est pas — sinon, qui peut écrire une ligne pourrait
/// inventer une primitive exécutable.
#[tokio::test]
async fn les_verbes_ne_vivent_pas_dans_une_table_ecrivable() {
    let db = base().await;

    // Aucun registre en base ne contient les verbes…
    for registre in ["verbe", "verbes", "primitive"] {
        assert!(
            solo_core::registre::codes(&db, registre).await.unwrap().is_empty(),
            "le registre « {registre} » ne doit pas exister : les verbes ne sont pas de la donnée"
        );
    }
    // …et pourtant le vocabulaire existe, complet, sans base du tout.
    assert!(verbe::tous().len() >= 5);
    assert!(verbe::obtenir("lancer-commande").is_some());
    db.close().await;
}

/// Le corollaire lisible : la source du registre est un tableau `const`, pas une
/// requête. Si un jour quelqu'un le remplace par une lecture en base, ce test
/// tombe — et c'est bien le but.
#[tokio::test]
async fn le_vocabulaire_est_un_tableau_du_code() {
    let manifeste = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(manifeste.join("src/verbe.rs")).unwrap();
    assert!(
        source.contains("pub const TOUS: &[Verbe]"),
        "le vocabulaire doit rester une constante du binaire"
    );
    for interdit in ["sqlx::query", "registre::"] {
        assert!(
            !source.contains(interdit),
            "le registre des verbes lit la base (« {interdit} ») : il est devenu extensible"
        );
    }
}

// ── 2. Une déclaration compose, elle n'invente pas ──────────────────────────

#[tokio::test]
async fn une_recette_qui_invente_un_verbe_est_refusee() {
    let db = base().await;
    vocabulaire(&db).await;

    let erreur = recette::declarer(&db, &recette_avec(vec![etape("rm-rf-slash")]))
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("rm-rf-slash"), "{erreur}");
    assert!(
        erreur.contains("code arbitraire"),
        "le refus doit dire pourquoi, sinon il passe pour une lourdeur : {erreur}"
    );
    assert!(
        erreur.contains("relue et compilée"),
        "le refus doit dire comment en ajouter un : {erreur}"
    );

    // Rien n'a été écrit : ni la recette, ni l'étape.
    assert!(recette::lister(&db).await.unwrap().is_empty());
    db.close().await;
}

#[tokio::test]
async fn une_recette_qui_compose_des_verbes_connus_est_acceptee() {
    let db = base().await;
    vocabulaire(&db).await;

    let r = recette::declarer(
        &db,
        &recette_avec(vec![etape("creer-dossier"), etape("lancer-commande")]),
    )
    .await
    .unwrap();

    assert_eq!(r.etapes.len(), 2);
    assert_eq!(r.etapes[0].verbe, "creer-dossier");
    assert_eq!(r.etapes[1].verbe, "lancer-commande");
    // Les arguments traversent sans être touchés : ils sont opaques au cœur.
    assert_eq!(r.etapes[0].arguments["cible"], "{{chemin-projet}}");
    db.close().await;
}

#[tokio::test]
async fn redeclarer_remplace_l_enchainement() {
    let db = base().await;
    vocabulaire(&db).await;

    recette::declarer(
        &db,
        &recette_avec(vec![etape("creer-dossier"), etape("lancer-commande")]),
    )
    .await
    .unwrap();
    recette::declarer(&db, &recette_avec(vec![etape("noter-valeur")]))
        .await
        .unwrap();

    let r = recette::obtenir(&db, "preparer-lancement").await.unwrap().unwrap();
    assert_eq!(r.etapes.len(), 1, "l'étape retirée doit disparaître");
    assert_eq!(r.etapes[0].verbe, "noter-valeur");
    db.close().await;
}

#[tokio::test]
async fn une_recette_sans_enchainement_reste_valide() {
    let db = base().await;
    vocabulaire(&db).await;

    // Une recette peut se déclarer avant d'être écrite : son état se constate
    // quand même, et c'est ce qui permet de préparer le terrain.
    let r = recette::declarer(&db, &recette_avec(vec![])).await.unwrap();
    assert!(r.etapes.is_empty());
    db.close().await;
}

// ── Le vocabulaire lui-même ─────────────────────────────────────────────────

#[tokio::test]
async fn chaque_verbe_dit_ce_qu_il_exige_et_ce_qu_il_defait() {
    // Un verbe sans capacité est disponible partout, navigateur compris ; c'est
    // ce qui permettra au cœur d'être portable sans amputer le vocabulaire.
    assert_eq!(verbe::obtenir("noter-valeur").unwrap().capacite, None);
    assert_eq!(
        verbe::obtenir("lancer-commande").unwrap().capacite,
        Some(verbe::RUNNER)
    );
    assert_eq!(
        verbe::obtenir("lire-secret").unwrap().capacite,
        Some(verbe::COFFRE)
    );

    // Ce qui ne se défait pas est déclaré comme tel (security.md §6).
    assert!(verbe::obtenir("lancer-commande").unwrap().irreversible);
    assert!(!verbe::obtenir("lire-secret").unwrap().irreversible);
}

#[tokio::test]
async fn le_refus_nomme_tous_les_inconnus_d_un_coup() {
    let erreur = verbe::exiger(&["noter-valeur", "hack-1", "hack-2"])
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("hack-1") && erreur.contains("hack-2"));
    // Et propose le vocabulaire réel plutôt que de laisser deviner.
    assert!(erreur.contains("lancer-commande"));
}
