//! Test de session **S62** — idéation `intrafassage`, tâche `intra-contexte-local`.
//!
//! « Déclarer, pour un projet, **où et comment** afficher. […] Il surcharge le
//! contexte global sans le remplacer. »
//!
//! Le moment décisif du thème : « deux sessions du même projet peuvent différer
//! légitimement — l'écran suit l'état, pas un gabarit ».

use solo_core::contexte_global::{self as ctxg, NouveauModule};
use solo_core::contexte_local::{self as ctxl, NouvellePage};
use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::sujet::{self, NouveauSujet};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s62_db_{}_{n}_{}",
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
    db
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Local".into(),
            chemin: format!("/tmp/s62p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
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

fn page(code: &str, titre: &str, ordre: i64, projet_id: Option<i64>) -> NouvellePage {
    NouvellePage {
        module_code: "git".into(),
        code: code.into(),
        titre: titre.into(),
        ordre,
        projet_id,
    }
}

/// **La cascade** : le socle vaut pour tous, le projet le surcharge — et le
/// socle reste valable ailleurs.
#[tokio::test]
async fn le_projet_surcharge_le_socle_sans_le_remplacer() {
    let db = base().await;
    let a = projet(&db).await;
    let b = projet(&db).await;

    ctxl::declarer_page(&db, &page("branches", "Branches", 0, None)).await.unwrap();
    ctxl::declarer_page(&db, &page("branches", "Mes branches", 0, Some(a)))
        .await
        .unwrap();

    let pages_a = ctxl::pages(&db, a, "git").await.unwrap();
    assert_eq!(pages_a.len(), 1, "à code égal, une seule page subsiste");
    assert_eq!(pages_a[0].titre, "Mes branches");

    let pages_b = ctxl::pages(&db, b, "git").await.unwrap();
    assert_eq!(pages_b[0].titre, "Branches", "le socle vaut toujours ailleurs");
}

/// **Retirer, pas seulement remplacer.** Un projet peut décider qu'une page du
/// socle n'a pas lieu d'être chez lui.
///
/// Sans `actif`, le seul moyen serait de déclarer une page sans composant : ça
/// marcherait, puisqu'une page vide n'existe pas, mais par accident plutôt que
/// par intention.
#[tokio::test]
async fn un_projet_peut_retirer_une_page_du_socle() {
    let db = base().await;
    let a = projet(&db).await;
    let b = projet(&db).await;

    ctxl::declarer_page(&db, &page("branches", "Branches", 0, None)).await.unwrap();
    ctxl::declarer_page(&db, &page("tags", "Tags", 1, None)).await.unwrap();

    ctxl::retirer_page(&db, a, "git", "tags").await.unwrap();

    let codes: Vec<String> = ctxl::pages(&db, a, "git")
        .await
        .unwrap()
        .into_iter()
        .map(|p| p.code)
        .collect();
    assert_eq!(codes, ["branches"]);
    assert_eq!(
        ctxl::pages(&db, b, "git").await.unwrap().len(),
        2,
        "retirer chez l'un ne retire pas chez l'autre"
    );
}

/// **Le moment décisif** : deux projets du même module présentent légitimement
/// autre chose.
///
/// C'est ce que le cadrage appelle une interface dynamique — elle suit l'état,
/// elle n'est pas un gabarit rempli.
#[tokio::test]
async fn deux_projets_du_meme_module_different_legitimement() {
    let db = base().await;
    let a = projet(&db).await;
    let b = projet(&db).await;
    for code in ["branches", "conflits", "publication"] {
        suj(&db, code).await;
    }

    ctxl::declarer_page(&db, &page("etat", "État", 0, None)).await.unwrap();
    ctxl::poser_composant(&db, "git", "etat", "branches", 0, None).await.unwrap();

    // Le projet A a des conflits en cours : sa page en parle.
    ctxl::poser_composant(&db, "git", "etat", "conflits", 1, Some(a)).await.unwrap();
    // Le projet B est prêt à publier.
    ctxl::poser_composant(&db, "git", "etat", "publication", 1, Some(b)).await.unwrap();

    let sujets = |v: Vec<solo_core::contexte_local::Composant>| -> Vec<String> {
        v.into_iter().map(|c| c.sujet_code).collect()
    };
    assert_eq!(
        sujets(ctxl::composants(&db, a, "git", "etat").await.unwrap()),
        ["branches", "conflits"]
    );
    assert_eq!(
        sujets(ctxl::composants(&db, b, "git", "etat").await.unwrap()),
        ["branches", "publication"]
    );
}

/// Une page vit dans un module admis — sinon elle est refusée, et le refus
/// rappelle le critère d'admission.
#[tokio::test]
async fn une_page_hors_module_est_refusee() {
    let db = base().await;
    let mut fautive = page("branches", "Branches", 0, None);
    fautive.module_code = "fantome".into();

    let message = ctxl::declarer_page(&db, &fautive).await.unwrap_err().to_string();
    assert!(message.contains("absent du catalogue"), "{message}");
    assert!(
        message.contains("quel problème il règle"),
        "le refus doit rappeler le critère d'admission : {message}"
    );
}

/// Un composant désignant un sujet inconnu est refusé.
///
/// Sinon la page aurait un trou silencieux — exactement le défaut que S58
/// supprime au niveau des vues.
#[tokio::test]
async fn un_composant_sur_un_sujet_inconnu_est_refuse() {
    let db = base().await;
    ctxl::declarer_page(&db, &page("etat", "État", 0, None)).await.unwrap();

    let message = ctxl::poser_composant(&db, "git", "etat", "inexistant", 0, None)
        .await
        .unwrap_err()
        .to_string();
    assert!(message.contains("sujet inconnu"), "{message}");
}

/// L'ordre est respecté, et il est déterministe à rang égal.
#[tokio::test]
async fn l_ordre_des_pages_et_des_composants_est_deterministe() {
    let db = base().await;
    let p = projet(&db).await;
    for code in ["c", "a", "b"] {
        suj(&db, code).await;
    }

    ctxl::declarer_page(&db, &page("z-page", "Z", 0, None)).await.unwrap();
    ctxl::declarer_page(&db, &page("a-page", "A", 0, None)).await.unwrap();
    for code in ["c", "a", "b"] {
        ctxl::poser_composant(&db, "git", "z-page", code, 0, None).await.unwrap();
    }

    // À `ordre` égal, le code départage — deux résolutions donnent le même écran.
    let pages: Vec<String> = ctxl::pages(&db, p, "git")
        .await
        .unwrap()
        .into_iter()
        .map(|x| x.code)
        .collect();
    assert_eq!(pages, ["a-page", "z-page"]);

    let sujets: Vec<String> = ctxl::composants(&db, p, "git", "z-page")
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.sujet_code)
        .collect();
    assert_eq!(sujets, ["a", "b", "c"]);
}

/// **Test structurel** — aucune colonne de filtre dans le contexte local.
///
/// C'est la garantie de `intra-selection-etanche`, posée ici parce qu'elle est
/// structurelle : faire dépendre la présence d'une page d'un critère de
/// sélection reviendrait à laisser un filtre redessiner une interface. La
/// colonne n'existe pas, donc la déclaration est inexprimable.
#[test]
fn aucune_declaration_ne_depend_d_un_filtre() {
    let migration = include_str!("../migrations/0042_contexte_local.sql");
    let schema: String = migration
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();

    for filtre in ["filtre", "selection", "critere", "condition", "where_"] {
        assert!(
            !schema.contains(filtre),
            "`{filtre}` dans le schéma : une zone dont la présence dépendrait d'une \
             sélection ferait redessiner l'interface par un filtre"
        );
    }
}

/// **Test structurel** — la cascade est écrite une seule fois.
///
/// Pages et composants suivent la même règle. L'écrire deux fois donnerait deux
/// cascades qui finiraient par diverger.
#[test]
fn la_cascade_est_ecrite_une_seule_fois() {
    let source = include_str!("../src/contexte_local.rs");
    assert_eq!(
        source.matches("fn cascader").count(),
        1,
        "une seule fonction de cascade"
    );
    let corps: String = source
        .lines()
        .skip_while(|l| !l.contains("pub async fn pages"))
        .take_while(|l| !l.contains("/* ── Composants"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        corps.contains("cascader("),
        "les pages doivent passer par la cascade partagée"
    );
}
