//! Test de session **S63** — idéation `intrafassage`, tâche
//! `intra-selection-etanche`.
//!
//! « Un contexte de sélection **instancie les feuilles** du graphe, il ne peut
//! ni ajouter, ni retirer, ni déplacer un nœud. »
//!
//! Le test qui porte la tâche est `la_selection_ne_change_jamais_la_topologie` :
//! quatre sélections très différentes, un seul et même arbre.

use solo_core::db::{self, Db};
use solo_core::graphe;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::selection::{Selection, TERMES_DE_TOPOLOGIE};
use solo_core::sujet::{self, NouveauSujet};
use solo_core::vue::{self, Moment, NouvelleVue};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s63_db_{}_{n}_{}",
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
    db
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Sel".into(),
            chemin: format!("/tmp/s63p-{n}"),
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

async fn v(db: &Db, sujet_code: &str, cible: &str) -> String {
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
    .unwrap()
    .uid
}

/// Un écran composé : `bord` → `commits` + `fichiers`.
async fn ecran(db: &Db) -> i64 {
    let p = projet(db).await;
    for code in ["bord", "commits", "fichiers"] {
        suj(db, code).await;
    }
    let bord = v(db, "bord", "grille").await;
    v(db, "commits", "liste-commits").await;
    v(db, "fichiers", "arbre-fichiers").await;
    graphe::composer_de(db, &bord, "commits", 0, true).await.unwrap();
    graphe::composer_de(db, &bord, "fichiers", 1, true).await.unwrap();
    p
}

/// **Le test qui porte la tâche.** Quatre sélections, un seul arbre.
///
/// « Affiner un résultat et changer un écran sont deux gestes distincts, et les
/// confondre revient à laisser un filtre redessiner une interface. »
#[tokio::test]
async fn la_selection_ne_change_jamais_la_topologie() {
    let db = base().await;
    let p = ecran(&db).await;

    let mut branche = Selection::aucune();
    branche.poser("branche", "main").unwrap();

    let mut depuis = Selection::aucune();
    depuis.poser("depuis", "2026-09-01").unwrap();

    let mut riche = Selection::aucune();
    riche.poser("branche", "feature/x").unwrap();
    riche.poser("auteur", "raphael").unwrap();
    riche.poser("depuis", "2026-01-01").unwrap();

    let reference: Vec<String> = topologie(&db, p, &Selection::aucune()).await;
    for selection in [&branche, &depuis, &riche] {
        assert_eq!(
            topologie(&db, p, selection).await,
            reference,
            "la sélection {:?} a modifié la topologie",
            selection.empreinte()
        );
    }
}

/// La topologie **après** instanciation par la sélection.
///
/// La résolution ne connaît pas la sélection : elle est posée ensuite, sur un
/// arbre déjà calculé. L'invariance est donc structurelle — mais elle reste
/// testée, parce qu'`instancier` pourrait très bien mal se comporter.
async fn topologie(db: &Db, p: i64, selection: &Selection) -> Vec<String> {
    graphe::resoudre(db, p, "bord", Moment::CoupDOeil, &[])
        .await
        .unwrap()
        .retenu
        .unwrap()
        .instancier(selection)
        .cibles()
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// **La sélection n'atteint que les feuilles.**
///
/// Un agencement n'interroge rien : il réunit des morceaux qui, eux, savent quoi
/// demander. C'est le correctif de l'inversion consignée par l'idéation
/// précédente — « la couche haute charge tout et filtre elle-même, à la place de
/// la couche qui aurait dû sélectionner ».
#[tokio::test]
async fn la_selection_n_atteint_que_les_feuilles() {
    let db = base().await;
    let p = ecran(&db).await;

    let mut sel = Selection::aucune();
    sel.poser("branche", "main").unwrap();

    let brut = graphe::resoudre(&db, p, "bord", Moment::CoupDOeil, &[])
        .await
        .unwrap()
        .retenu
        .unwrap();
    assert!(
        brut.morceaux.iter().all(|m| m.selection.is_none()),
        "à la sortie de la résolution, aucune feuille ne porte de sélection :          l'arbre est gardable tel quel"
    );

    let retenu = brut.instancier(&sel);

    assert!(
        retenu.selection.is_none(),
        "le nœud composé n'interroge rien : il ne doit pas porter de sélection"
    );
    assert_eq!(retenu.morceaux.len(), 2);
    for feuille in &retenu.morceaux {
        assert_eq!(
            feuille.selection.as_ref().and_then(|s| s.valeur("branche")),
            Some("main"),
            "chaque feuille reçoit les critères pour restreindre ce qu'elle demande"
        );
    }
}

/// **Le refus qui compte** : un critère ne peut pas nommer un élément de
/// topologie.
///
/// Rien n'empêche techniquement d'écrire `poser("page", "conflits")` — ce qui
/// l'empêche est ce module. Sans ce refus, l'étanchéité serait une convention.
#[test]
fn un_critere_ne_peut_pas_nommer_un_element_de_topologie() {
    for terme in TERMES_DE_TOPOLOGIE {
        let mut sel = Selection::aucune();
        let message = sel.poser(terme, "peu importe").unwrap_err().to_string();
        assert!(
            message.contains("refusé"),
            "« {terme} » aurait dû être refusé : {message}"
        );
        assert!(
            message.contains("contexte local"),
            "le refus doit dire où le geste appartient réellement : {message}"
        );
        assert!(sel.vide(), "un critère refusé ne doit pas être posé");
    }
}

/// Ce qui affine un résultat passe sans difficulté.
#[test]
fn ce_qui_affine_un_resultat_passe() {
    let mut sel = Selection::aucune();
    for (clef, valeur) in [
        ("branche", "main"),
        ("auteur", "raphael"),
        ("depuis", "2026-09-01"),
        ("etat", "en-cours"),
    ] {
        sel.poser(clef, valeur).unwrap();
    }
    assert_eq!(sel.len(), 4);
    assert_eq!(sel.valeur("branche"), Some("main"));
}

/// L'empreinte est **stable** : deux sélections équivalentes la produisent
/// identique, quel que soit l'ordre de pose.
///
/// C'est ce qui permettra à la résolution gardée (`intra-resolution-gardee`) de
/// reconnaître une instanciation déjà calculée. Un `HashMap` aurait suffi pour
/// stocker, pas pour cette garantie.
#[test]
fn l_empreinte_est_stable_quel_que_soit_l_ordre() {
    let mut a = Selection::aucune();
    a.poser("branche", "main").unwrap();
    a.poser("auteur", "raphael").unwrap();

    let mut b = Selection::aucune();
    b.poser("auteur", "raphael").unwrap();
    b.poser("branche", "main").unwrap();

    assert_eq!(a.empreinte(), b.empreinte());
    assert_eq!(a, b);
}

/// La casse et les espaces ne créent pas deux critères pour une même chose.
#[test]
fn la_clef_est_normalisee() {
    let mut sel = Selection::aucune();
    sel.poser("  Branche ", " main ").unwrap();
    assert_eq!(sel.valeur("BRANCHE"), Some("main"));
    assert_eq!(sel.len(), 1);

    // Et le refus attrape aussi les variantes de casse.
    assert!(sel.poser("PAGE", "x").is_err());
}

/// **Test structurel** — la règle vit dans la descente, une seule fois.
///
/// « La règle vit alors dans la descente, une seule fois, au lieu d'être redite
/// dans chaque vue. » Le graphe ne doit lire aucun critère : il transporte la
/// sélection sans jamais l'interpréter, exactement comme il transporte le nom
/// d'une cible sans le lire.
#[test]
fn le_graphe_transporte_la_selection_sans_l_interpreter() {
    let source = include_str!("../src/graphe.rs");
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    for lecture in ["selection.valeur", "selection.criteres()", "empreinte()"] {
        assert!(
            !code.contains(lecture),
            "`{lecture}` dans graphe.rs : la sélection serait interprétée en route, \
             et la règle cesserait de vivre à un seul endroit"
        );
    }
    // Elle n'est posée qu'une fois, sur la feuille.
    assert_eq!(
        code.matches("selection: feuille.then").count(),
        1,
        "la sélection ne doit être instanciée qu'à un seul endroit du parcours"
    );
}
