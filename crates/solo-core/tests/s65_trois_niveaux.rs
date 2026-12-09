//! Test de session **S65** — idéation `intrafassage`, tâche `intra-trois-niveaux`.
//!
//! « Module, page, composant — **et pas quatre**. […] Conséquence immédiate et
//! voulue : une page qui n'a rien à montrer n'existe pas. »
//!
//! Le moment décisif du thème : **l'onglet vide a disparu**, et sans qu'on ait
//! eu à le traiter.

use solo_core::contexte_global::{self as ctxg, NouveauModule};
use solo_core::contexte_local::{self as ctxl, NouvellePage};
use solo_core::db::{self, Db};
use solo_core::groupe::{self, NouveauGroupe};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::squelette;
use solo_core::sujet::{self, NouveauSujet};
use solo_core::vue::{self, Moment, NouvelleVue};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Une base avec un groupe `web`, un module `git`, et un projet dedans.
async fn monde() -> (Db, i64) {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s65_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let db = db::connect(&dossier.join("solo.db")).await.unwrap();

    registre::definir(
        &db,
        &NouvelleEntree {
            registre: sujet::REGISTRE_GENRE.into(),
            code: "bloc".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();

    groupe::declarer(
        &db,
        &NouveauGroupe {
            code: "web".into(),
            nom: "Web".into(),
            ressemblance: "du Laravel avec un dépôt git".into(),
            ordre: 0,
        },
    )
    .await
    .unwrap();

    ctxg::admettre(
        &db,
        &NouveauModule {
            code: "git".into(),
            titre: "Git".into(),
            icone: "git-branch".into(),
            probleme: "voir l'état du dépôt sans ouvrir de client git".into(),
        },
    )
    .await
    .unwrap();
    ctxg::organiser(&db, "web", "git", 0, "").await.unwrap();

    let p = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Squelette".into(),
            chemin: format!("/tmp/s65p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
    groupe::rattacher(&db, "web", p).await.unwrap();

    (db, p)
}

async fn suj(db: &Db, code: &str) {
    sujet::declarer(
        db,
        &NouveauSujet {
            genre: "bloc".into(),
            code: code.into(),
            libelle: code.into(),
            description: String::new(),
        },
    )
    .await
    .unwrap();
}

async fn v(db: &Db, sujet_code: &str, cible: &str) {
    vue::declarer(
        db,
        &NouvelleVue {
            sujet_code: sujet_code.into(),
            genre: "visualisation".into(),
            cible: cible.into(),
            cout_rendu: 1,
            cout_attention: 1,
            projet_id: None,
            capacite_requise: None,
            moment_opportun: None,
            condition_opportune: None,
            sujet_opportun: None,
            synthese: false,
            cible_brut: None,
            cran: None,
        },
    )
    .await
    .unwrap();
}

async fn page(db: &Db, code: &str, titre: &str, ordre: i64) {
    ctxl::declarer_page(
        db,
        &NouvellePage {
            module_code: "git".into(),
            code: code.into(),
            titre: titre.into(),
            ordre,
            projet_id: None,
        },
    )
    .await
    .unwrap();
}

/// **Le moment décisif** : l'onglet vide a disparu, et il dit pourquoi.
#[tokio::test]
async fn l_onglet_vide_a_disparu() {
    let (db, p) = monde().await;
    suj(&db, "branches").await;
    v(&db, "branches", "liste-branches").await;

    page(&db, "etat", "État", 0).await;
    ctxl::poser_composant(&db, "git", "etat", "branches", 0, None).await.unwrap();

    // Une page déclarée, mais sans aucun composant.
    page(&db, "vide", "Vide", 1).await;

    let s = squelette::assembler(&db, p, Moment::CoupDOeil, &[]).await.unwrap();
    let codes: Vec<&str> = s.modules[0].pages.iter().map(|x| x.code.as_str()).collect();
    assert_eq!(codes, ["etat"], "une page sans composant n'est pas rendue");

    assert_eq!(
        s.pages_sans_contenu,
        vec!["git/vide".to_string()],
        "et son absence est constatable, pas mystérieuse — sinon on la redéclare \
         en boucle"
    );
}

/// Un module dont **toutes** les pages sont vides n'occupe pas la navigation
/// basse.
#[tokio::test]
async fn un_module_sans_page_n_est_pas_rendu() {
    let (db, p) = monde().await;
    page(&db, "vide", "Vide", 0).await;

    let s = squelette::assembler(&db, p, Moment::CoupDOeil, &[]).await.unwrap();
    assert!(
        s.modules.is_empty(),
        "un module vide occuperait une place pour ne rien montrer"
    );
    assert_eq!(s.pages_sans_contenu, vec!["git/vide".to_string()]);
}

/// Les trois niveaux, peuplés, dans l'ordre déclaré.
#[tokio::test]
async fn les_trois_niveaux_sont_peuples_dans_l_ordre() {
    let (db, p) = monde().await;
    for code in ["branches", "commits", "tags"] {
        suj(&db, code).await;
        v(&db, code, &format!("v-{code}")).await;
    }

    page(&db, "z-histoire", "Histoire", 1).await;
    page(&db, "a-etat", "État", 0).await;
    ctxl::poser_composant(&db, "git", "a-etat", "branches", 0, None).await.unwrap();
    ctxl::poser_composant(&db, "git", "a-etat", "tags", 1, None).await.unwrap();
    ctxl::poser_composant(&db, "git", "z-histoire", "commits", 0, None).await.unwrap();

    let s = squelette::assembler(&db, p, Moment::CoupDOeil, &[]).await.unwrap();

    assert_eq!(s.modules.len(), 1);
    assert_eq!(s.modules[0].code, "git");
    assert_eq!(
        s.modules[0].probleme, "voir l'état du dépôt sans ouvrir de client git",
        "le problème du module remonte jusqu'au client : c'est ce qu'une infobulle \
         doit pouvoir dire"
    );

    let pages: Vec<&str> = s.modules[0].pages.iter().map(|x| x.code.as_str()).collect();
    assert_eq!(pages, ["a-etat", "z-histoire"]);

    let sujets: Vec<&str> = s.modules[0].pages[0]
        .composants
        .iter()
        .map(|c| c.sujet_code.as_str())
        .collect();
    assert_eq!(sujets, ["branches", "tags"]);
    assert_eq!(s.profondeur(), 3);
    assert_eq!(s.sujets_montres(), ["branches", "tags", "commits"]);
}

/// Un composant qu'on n'a pas su montrer **descend au plancher** au lieu de
/// disparaître, et n'efface pas sa page.
///
/// Le test a changé de forme en S66 : avant la dégradation, un sujet sans vue
/// était « perdu » et listé à part. Il ne l'est plus — il devient une mention
/// fabriquée depuis son libellé. C'est ce que veut dire « l'échelle ne descend
/// jamais à zéro ».
#[tokio::test]
async fn un_sujet_sans_vue_descend_au_plancher_sans_effacer_sa_page() {
    let (db, p) = monde().await;
    suj(&db, "branches").await;
    v(&db, "branches", "liste-branches").await;
    // Déclaré, mais aucune vue ne sait le montrer.
    suj(&db, "orphelin").await;

    page(&db, "etat", "État", 0).await;
    ctxl::poser_composant(&db, "git", "etat", "branches", 0, None).await.unwrap();
    ctxl::poser_composant(&db, "git", "etat", "orphelin", 1, None).await.unwrap();

    let s = squelette::assembler(&db, p, Moment::CoupDOeil, &[]).await.unwrap();
    let page = &s.modules[0].pages[0];
    assert_eq!(page.composants.len(), 1);
    assert_eq!(
        page.reste.len(),
        1,
        "ce qu'on n'a pas su montrer va dans l'endroit du reste, jamais dans le vide"
    );
    assert_eq!(page.reste[0].sujet_code, "orphelin");
    assert_eq!(
        page.reste[0].libelle, "orphelin",
        "la mention se fabrique depuis le libellé du sujet, qui existe toujours"
    );
    assert!(
        s.sujets_atteignables().contains(&"orphelin"),
        "tout sujet déclaré reste atteignable"
    );
}

/// Un projet **sans groupe** n'a pas d'organisation, donc pas de squelette — et
/// ce n'est pas une erreur.
///
/// C'est l'état des 43 projets du dépôt aujourd'hui. Le socle
/// (`intra-socle-presentation`) est ce qui le règlera.
#[tokio::test]
async fn un_projet_sans_groupe_rend_un_squelette_vide_sans_erreur() {
    let (db, _) = monde().await;
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let orphelin = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Sans groupe".into(),
            chemin: format!("/tmp/s65o-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;

    let s = squelette::assembler(&db, orphelin, Moment::CoupDOeil, &[]).await.unwrap();
    assert!(s.modules.is_empty());
    assert_eq!(s.profondeur(), 0);
}

/// **Test structurel — trois niveaux, et pas quatre.**
///
/// « Chaque niveau supplémentaire double la distance moyenne à une donnée sans
/// doubler ce qu'on peut montrer, et l'ajout se fait toujours pour de bonnes
/// raisons locales. Borner la profondeur par la forme est plus solide que la
/// borner par la discipline. »
///
/// Le test lit les types : `ComposantRendu` — le niveau 3 — ne doit contenir
/// aucune collection d'un type du squelette. Un quatrième niveau serait donc
/// impossible sans faire rougir ce test.
#[test]
fn le_squelette_a_exactement_trois_niveaux() {
    let source = include_str!("../src/squelette.rs");

    let composant: String = source
        .lines()
        .skip_while(|l| !l.contains("pub struct ComposantRendu"))
        .take_while(|l| !l.contains("pub struct PageRendue"))
        .collect::<Vec<_>>()
        .join("\n");
    for imbrication in ["Vec<PageRendue>", "Vec<ComposantRendu>", "Vec<ModuleRendu>"] {
        assert!(
            !composant.contains(imbrication),
            "`{imbrication}` dans ComposantRendu : ce serait un quatrième niveau"
        );
    }

    // Et la chaîne d'imbrication est bien celle-là, une fois chacune.
    assert_eq!(source.matches("pub modules: Vec<ModuleRendu>").count(), 1);
    assert_eq!(source.matches("pub pages: Vec<PageRendue>").count(), 1);
    assert_eq!(source.matches("pub composants: Vec<ComposantRendu>").count(), 1);
}

/// **Le squelette passe par la garde**, jamais par le graphe en direct.
///
/// C'est la fonction appelée à chaque ouverture d'écran : l'appeler sur
/// `graphe::resoudre` ferait repayer une résolution à chaque image, ce que
/// `intra-resolution-gardee` vient exactement de supprimer.
#[test]
fn le_squelette_passe_par_la_garde() {
    let source = include_str!("../src/squelette.rs");
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        code.contains("densite::appliquer"),
        "le squelette passe par la densité, qui passe elle-même par la garde"
    );
    assert!(
        !code.contains("graphe::resoudre"),
        "le squelette ne doit jamais appeler le graphe en direct"
    );

    // Et la densité, elle, passe par la garde **sur le chemin heureux**.
    //
    // La règle exacte : `au_cran` — appelée pour chaque sujet de chaque page —
    // doit passer par la garde. `pourquoi_pas` a le droit d'appeler le graphe en
    // direct, parce qu'elle ne s'exécute que **quand un sujet est déjà en train
    // de descendre** : elle sert à dire la vraie raison, et ce diagnostic n'a pas
    // à être gardé.
    //
    // Formuler la règle ainsi plutôt que « jamais le graphe » évite le pire des
    // deux mondes : un test qui interdit trop finit par être désarmé.
    let densite = include_str!("../src/densite.rs");
    let au_cran: String = densite
        .lines()
        .skip_while(|l| !l.contains("pub async fn au_cran"))
        .take_while(|l| !l.contains("async fn pourquoi_pas"))
        .collect::<Vec<_>>()
        .join("
");
    assert!(
        au_cran.contains("resolution::resoudre_garde_au_cran"),
        "au_cran est le chemin normal d'un affichage : il doit passer par la garde"
    );
    assert!(
        !au_cran.contains("graphe::resoudre"),
        "au_cran ne doit pas repayer une résolution"
    );

    let diagnostic: String = densite
        .lines()
        .skip_while(|l| !l.contains("async fn pourquoi_pas"))
        .take_while(|l| !l.contains("pub async fn degrader"))
        .collect::<Vec<_>>()
        .join("
");
    assert!(
        diagnostic.contains("graphe::resoudre_au_cran"),
        "pourquoi_pas doit bien aller chercher les raisons à la source"
    );
}
