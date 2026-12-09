//! Test de session **S38** — phase D, tâche `archi-mesure-fiabilite`.
//!
//! « Compter, pour chaque déclaration, ses exécutions, ses aboutissements, ses
//! échecs et son coût constaté. **Choisir entre deux fournisseurs redevient la
//! comparaison de deux nombres mesurés**, ce qui corrige silencieusement les
//! coûts supposés écrits à la main. »
//!
//! L'attendu tient en une phrase, et un seul test le prouve : deux voies, un
//! coût écrit à la main **à l'envers de la réalité**, et l'ordre qui se remet à
//! l'endroit une fois la mesure faite. Tout le reste de ce fichier protège cette
//! propriété — et surtout, protège ce que la mesure **n'a pas le droit** de
//! toucher.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, Moment, NouveauFournisseur};
use solo_core::mesure::{self, Issue, OBSERVATIONS_MIN};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Etape, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s38_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Mesure".into(),
            chemin: format!("/tmp/s38p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn declarer(db: &Db, code: &str) {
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

async fn voie(
    db: &Db,
    concept: &str,
    genre: &str,
    cible: Option<&str>,
    machine: i64,
    attention: i64,
) -> fournisseur::Fournisseur {
    fournisseur::declarer(
        db,
        &NouveauFournisseur {
            concept: concept.into(),
            genre: genre.into(),
            cible: cible.map(str::to_string),
            cout_machine: machine,
            cout_attention: attention,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        },
    )
    .await
    .unwrap()
}

/// Fait tourner une déclaration `n` fois, chacune aboutie et longue de `duree`.
async fn tourner(db: &Db, genre: &str, sujet: &str, n: i64, duree_ms: i64) {
    for _ in 0..n {
        mesure::enregistrer(db, genre, sujet, Issue::Abouti, duree_ms)
            .await
            .unwrap();
    }
}

// ── L'attendu de la tâche ───────────────────────────────────────────────────

/// **Le test de la session.** Deux voies pour le même concept ; celle qui est
/// déclarée bon marché est en réalité lente, l'autre l'inverse. Avant la mesure,
/// la déclaration commande. Après, ce sont deux nombres mesurés qui commandent —
/// et l'ordre s'inverse **sans que personne n'ait réécrit quoi que ce soit**.
#[tokio::test]
async fn deux_nombres_mesures_renversent_deux_couts_supposes() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, "version-outil").await;

    // Écrit à la main : « l'adaptateur est presque gratuit, le calcul est cher ».
    let adaptateur = voie(&db, "version-outil", "adaptateur", None, 1, 0).await;
    let calcul = voie(&db, "version-outil", "calcul", None, 3, 0).await;

    let avant = fournisseur::pour(&db, p, "version-outil", Moment::Repos)
        .await
        .unwrap();
    assert_eq!(avant[0].genre, "adaptateur", "la déclaration commande d'abord");

    // La réalité : l'adaptateur met 10 s, le calcul 40 ms.
    tourner(&db, mesure::FOURNISSEUR, &adaptateur.uid, 6, 10_000).await;
    tourner(&db, mesure::FOURNISSEUR, &calcul.uid, 6, 40).await;

    let apres = mesure::voies_corrigees(&db, p, "version-outil", Moment::Repos)
        .await
        .unwrap();
    assert_eq!(
        apres.voies[0].genre, "calcul",
        "après mesure, c'est le calcul qui passe devant"
    );
    assert_eq!(apres.corrections.len(), 2, "les deux coûts supposés étaient faux");

    // La correction est **rendue**, pas cachée : « silencieusement » veut dire
    // « sans que personne ait à réécrire la déclaration », pas « sans que
    // personne ne le sache ».
    let sur_adaptateur = apres
        .corrections
        .iter()
        .find(|c| c.genre == "adaptateur")
        .expect("l'adaptateur devait être corrigé");
    assert_eq!(sur_adaptateur.cout_declare, 1);
    assert_eq!(sur_adaptateur.cout_mesure, 3);
    assert_eq!(sur_adaptateur.cout_constate_ms, 10_000);
    assert!(sur_adaptateur.parce_que.contains("10000 ms"), "{}", sur_adaptateur.parce_que);

    db.close().await;
}

/// La mesure **ne réécrit pas la déclaration**. C'est ce qui distingue une
/// correction d'un écrasement : la supposition d'origine reste lisible, donc
/// discutable, et l'écran des voies montre ce qui a été décidé — pas ce que la
/// dernière semaine a produit.
#[tokio::test]
async fn la_ligne_declaree_n_est_jamais_reecrite() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, "chemin-depot").await;
    let v = voie(&db, "chemin-depot", "adaptateur", None, 0, 0).await;

    tourner(&db, mesure::FOURNISSEUR, &v.uid, 8, 5_000).await;
    let corrige = mesure::voies_corrigees(&db, p, "chemin-depot", Moment::Repos)
        .await
        .unwrap();
    assert_eq!(corrige.voies[0].cout_machine, 3, "le classement voit 3");

    let en_base = fournisseur::pour(&db, p, "chemin-depot", Moment::Repos)
        .await
        .unwrap();
    assert_eq!(en_base[0].cout_machine, 0, "la déclaration dit toujours 0");
    db.close().await;
}

// ── Ce que la mesure n'a pas le droit de faire ──────────────────────────────

/// **La garde de S19.** Le coût d'attention ne se mesure pas : une durée ne dit
/// rien de ce qu'une interruption coûte à quelqu'un. Le mesurer reviendrait à
/// refaire, par la porte de derrière, l'erreur que `archi-cout-attention` a
/// corrigée — traiter la personne comme une ressource au prix chronométrable.
#[tokio::test]
async fn la_mesure_ne_touche_jamais_au_cout_d_attention() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, "nom-client").await;
    let question = voie(&db, "nom-client", "question", None, 0, 3).await;

    // Une question à laquelle on répond en 20 ms reste une interruption.
    tourner(&db, mesure::FOURNISSEUR, &question.uid, 10, 20).await;

    let corrige = mesure::voies_corrigees(&db, p, "nom-client", Moment::Repos)
        .await
        .unwrap();
    assert_eq!(
        corrige.voies[0].cout_attention, 3,
        "aucune durée ne peut abaisser le prix d'une interruption"
    );

    // Et le module ne prétend nulle part le contraire : la structure de
    // correction ne porte qu'un seul coût.
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/mesure.rs"),
    )
    .unwrap();
    let bloc = source
        .split("pub struct Correction")
        .nth(1)
        .expect("la struct doit exister")
        .split("\n}")
        .next()
        .unwrap();
    assert!(
        !bloc.contains("attention"),
        "la correction ne doit pas même avoir un champ d'attention"
    );
    db.close().await;
}

/// Sous le seuil d'observations, **la déclaration tient**. Trois exécutions ne
/// réfutent pas une supposition ; elles la contredisent au mieux une fois.
#[tokio::test]
async fn une_mesure_trop_maigre_ne_renverse_rien() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, "url-depot").await;
    let v = voie(&db, "url-depot", "adaptateur", None, 0, 0).await;

    tourner(&db, mesure::FOURNISSEUR, &v.uid, OBSERVATIONS_MIN - 1, 20_000).await;
    let corrige = mesure::voies_corrigees(&db, p, "url-depot", Moment::Repos)
        .await
        .unwrap();
    assert!(corrige.corrections.is_empty(), "{OBSERVATIONS_MIN} exécutions sont exigées");
    assert_eq!(corrige.voies[0].cout_machine, 0);

    // Une de plus, et la mesure prend la main.
    tourner(&db, mesure::FOURNISSEUR, &v.uid, 1, 20_000).await;
    let corrige = mesure::voies_corrigees(&db, p, "url-depot", Moment::Repos)
        .await
        .unwrap();
    assert_eq!(corrige.corrections.len(), 1);
    db.close().await;
}

/// Le seuil est une **constante déclarée**, pas un réglage dérivé des données
/// qu'il filtre (`archi-classe-operation`, S34). Un seuil de confiance calculé
/// sur son propre échantillon finit par se croire lui-même.
#[test]
fn le_seuil_de_confiance_ne_se_calcule_pas() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/mesure.rs"),
    )
    .unwrap();
    assert!(
        source.contains("pub const OBSERVATIONS_MIN: i64 = 5;"),
        "le seuil doit rester une constante littérale du binaire"
    );
    // Et il n'est pas relu depuis la base, ce qui reviendrait au même.
    let production: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !production.contains("SELECT AVG"),
        "aucune moyenne ne doit servir à fixer un seuil"
    );
}

// ── Les quatre nombres eux-mêmes ────────────────────────────────────────────

/// Le coût constaté se compte **par aboutissement**, pas par tentative. Une voie
/// qui échoue la moitié du temps a consommé du temps sans rien livrer, et ce
/// temps-là compte contre elle — sans qu'aucune pénalité ad hoc soit nécessaire.
#[tokio::test]
async fn les_echecs_se_paient_dans_le_cout_sans_regle_supplementaire() {
    let db = base().await;
    for _ in 0..5 {
        mesure::enregistrer(&db, mesure::RECETTE, "fragile", Issue::Abouti, 1_000)
            .await
            .unwrap();
        mesure::enregistrer(&db, mesure::RECETTE, "fragile", Issue::Echoue, 1_000)
            .await
            .unwrap();
    }
    let m = mesure::lire(&db, mesure::RECETTE, "fragile")
        .await
        .unwrap()
        .unwrap();
    assert_eq!((m.executions, m.aboutissements, m.echecs), (10, 5, 5));
    assert_eq!(m.fiabilite(), Some(0.5));
    // 10 s au total, 5 résultats : 2 s par résultat, pas 1 s par tentative.
    assert_eq!(m.cout_constate_ms(), Some(2_000));

    // Une voie sûre à la même durée par tentative coûte deux fois moins.
    tourner(&db, mesure::RECETTE, "sure", 10, 1_000).await;
    let sure = mesure::lire(&db, mesure::RECETTE, "sure").await.unwrap().unwrap();
    assert_eq!(sure.cout_constate_ms(), Some(1_000));
    db.close().await;
}

/// Une exécution n'ajoute **pas** de ligne : elle incrémente. Le journal, dit
/// l'idéation, ne doit pas devenir le goulot qu'il est chargé d'observer.
#[tokio::test]
async fn mesurer_n_ecrit_pas_une_ligne_par_execution() {
    let db = base().await;
    tourner(&db, mesure::RECETTE, "boucle", 50, 10).await;

    let (lignes,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM mesure")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(lignes, 1, "50 exécutions, une seule ligne");
    let m = mesure::lire(&db, mesure::RECETTE, "boucle")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(m.executions, 50);
    assert_eq!(m.duree_totale_ms, 500);
    db.close().await;
}

/// Seules les déclarations qui **s'exécutent** se mesurent. Un concept ne
/// s'exécute pas ; le refuser à l'écriture évite une table qui compterait des
/// choses dont personne ne saurait dire ce que « aboutir » veut dire.
#[tokio::test]
async fn on_ne_mesure_que_ce_qui_s_execute() {
    let db = base().await;
    let erreur = mesure::enregistrer(&db, "concept", "port-dev", Issue::Abouti, 10)
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("genre mesurable inconnu"), "{erreur}");
    assert!(erreur.contains("s'exécutent"), "le refus doit dire pourquoi");
    db.close().await;
}

// ── Ce que la mesure d'une recette entraîne ─────────────────────────────────

/// Une voie de genre `recette` délègue : c'est la **recette** qui s'exécute,
/// donc c'est elle qu'on mesure. Conséquence — dérouler une recette corrige d'un
/// coup le coût de toutes les voies qui y mènent, sans rien déclarer de plus.
/// C'est exactement le « silencieusement » de l'idéation.
#[tokio::test]
async fn mesurer_une_recette_corrige_les_voies_qui_y_menent() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, "chemin-projet").await;
    declarer(&db, "arbre-fichiers").await;

    recette::declarer(
        &db,
        &NouvelleRecette {
            code: "scanner".into(),
            libelle: None,
            description: None,
            produit: "arbre-fichiers".into(),
            classe: "court".into(),
            ingredients: vec![Ingredient {
                concept: "chemin-projet".into(),
                requis: true,
                ordre: 1,
            }],
            etapes: vec![Etape {
                ordre: 1,
                verbe: "ingerer-projet".into(),
                arguments: serde_json::json!({}),
            }],
        },
    )
    .await
    .unwrap();

    // La voie déclare « presque gratuit » ; elle n'a jamais tourné.
    voie(&db, "arbre-fichiers", "recette", Some("scanner"), 0, 0).await;

    // On ne mesure **pas** la voie : on mesure la recette.
    tourner(&db, mesure::RECETTE, "scanner", 6, 12_000).await;

    let corrige = mesure::voies_corrigees(&db, p, "arbre-fichiers", Moment::Repos)
        .await
        .unwrap();
    assert_eq!(corrige.corrections.len(), 1, "la voie hérite de la mesure de sa cible");
    assert_eq!(corrige.corrections[0].cout_mesure, 3);
    assert_eq!(corrige.voies[0].cout_machine, 3);
    db.close().await;
}

// ── La frontière de S37 tient ───────────────────────────────────────────────

/// Mesurer suppose une horloge, et une horloge est **située** (S37). Le cœur ne
/// la consulte donc pas : la durée lui est apportée par l'agent. Sans cette
/// règle, la première fonctionnalité qui mesure quoi que ce soit refait passer
/// le système par la frontière fermée la session précédente.
#[test]
fn le_coeur_ne_chronometre_pas_lui_meme() {
    let coeur = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/mesure.rs"),
    )
    .unwrap();
    for horloge in ["Instant::now", "SystemTime::now", "std::time::"] {
        assert!(
            !coeur.contains(horloge),
            "le cœur ne doit pas appeler « {horloge} » : la durée lui est apportée"
        );
    }
    assert!(
        coeur.contains("duree_ms: i64"),
        "la durée doit être un argument, pas une lecture"
    );

    // Et elle est apportée depuis l'agent, où l'horloge est légitime.
    let agent = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../solo-agent/src/execution.rs"),
    )
    .unwrap();
    assert!(
        agent.contains("std::time::Instant::now()"),
        "l'agent chronomètre : c'est lui qui a le droit"
    );
}
