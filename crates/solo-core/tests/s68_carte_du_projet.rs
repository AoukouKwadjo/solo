//! Test de session **S68** — idéation `intrafassage`, tâche
//! `intra-carte-du-projet`.
//!
//! « Offrir une vue qui montre **le graphe lui-même** : ce que ce projet
//! contient, où c'est rangé, à quelle distance, et **ce qui a été mentionné sans
//! être montré**. »

use solo_core::carte::{self, Genre, Lien};
use solo_core::contexte_global::{self as ctxg, NouveauModule};
use solo_core::contexte_local::{self as ctxl, NouvellePage};
use solo_core::db::{self, Db};
use solo_core::densite::Cran;
use solo_core::distance::DEGRES_MAX;
use solo_core::groupe::{self, NouveauGroupe};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::sujet::{self, NouveauSujet};
use solo_core::vue::{self, Moment, NouvelleVue};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn monde() -> (Db, i64) {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s68_db_{}_{n}_{}",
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
            ressemblance: "du Laravel avec un dépôt".into(),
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
            probleme: "voir l'état du dépôt sans client git".into(),
        },
    )
    .await
    .unwrap();
    ctxg::organiser(&db, "web", "git", 0, "").await.unwrap();
    ctxl::declarer_page(
        &db,
        &NouvellePage {
            module_code: "git".into(),
            code: "etat".into(),
            titre: "État".into(),
            ordre: 0,
            projet_id: None,
        },
    )
    .await
    .unwrap();

    let p = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Carte".into(),
            chemin: format!("/tmp/s68p-{n}"),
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

async fn suj(db: &Db, code: &str, libelle: &str) {
    sujet::declarer(
        db,
        &NouveauSujet {
            genre: "bloc".into(),
            code: code.into(),
            libelle: libelle.into(),
            description: String::new(),
        },
    )
    .await
    .unwrap();
}

fn brute(sujet_code: &str, cible: &str, attention: i64) -> NouvelleVue {
    NouvelleVue {
        sujet_code: sujet_code.into(),
        genre: "tableau".into(),
        cible: cible.into(),
        cout_rendu: 0,
        cout_attention: attention,
        projet_id: None,
        capacite_requise: None,
        moment_opportun: None,
        condition_opportune: None,
        sujet_opportun: None,
        synthese: false,
        cible_brut: None,
        cran: None,
    }
}

/// **Le graphe se montre lui-même** : projet → module → page → sujet.
#[tokio::test]
async fn la_carte_montre_le_graphe_lui_meme() {
    let (db, p) = monde().await;
    suj(&db, "branches", "Branches").await;
    vue::declarer(&db, &brute("branches", "liste", 1)).await.unwrap();
    ctxl::poser_composant(&db, "git", "etat", "branches", 0, None).await.unwrap();

    let c = carte::du_projet(&db, p, Moment::CoupDOeil, &[]).await.unwrap();

    assert_eq!(c.du_genre(Genre::Projet).len(), 1);
    assert_eq!(c.du_genre(Genre::Module).len(), 1);
    assert_eq!(c.du_genre(Genre::Page).len(), 1);
    assert_eq!(c.du_genre(Genre::Sujet).len(), 1);

    // Et la chaîne d'appartenance est complète.
    let chaine: Vec<(&str, &str)> = c
        .aretes
        .iter()
        .filter(|a| a.lien == Lien::Contient)
        .map(|a| (a.de.as_str(), a.vers.as_str()))
        .collect();
    assert!(chaine.contains(&(format!("projet:{p}").as_str(), "module:git")));
    assert!(chaine.contains(&("module:git", "page:git/etat")));
    assert!(chaine.contains(&("page:git/etat", "sujet:branches")));
}

/// **Les distances sont visibles**, et la borne aussi.
///
/// C'est le seul endroit où le nombre de gestes devient lisible pour la personne
/// plutôt que pour le développeur. Sans `degres_max`, un « 2 » ne veut rien dire.
#[tokio::test]
async fn les_distances_et_la_borne_sont_visibles() {
    let (db, p) = monde().await;
    suj(&db, "branches", "Branches").await;
    vue::declarer(&db, &brute("branches", "liste", 1)).await.unwrap();
    ctxl::poser_composant(&db, "git", "etat", "branches", 0, None).await.unwrap();

    let c = carte::du_projet(&db, p, Moment::CoupDOeil, &[]).await.unwrap();

    assert_eq!(c.degres_max, DEGRES_MAX);
    assert_eq!(c.noeud("module:git").unwrap().degres, Some(1));
    assert_eq!(c.noeud("page:git/etat").unwrap().degres, Some(2));

    let sujet = c.noeud("sujet:branches").unwrap();
    assert_eq!(sujet.degres, Some(2));
    assert_eq!(
        sujet.chemin,
        vec![
            "ouvrir le module « git »".to_string(),
            "ouvrir la page « etat »".to_string()
        ],
        "le chemin en toutes lettres accompagne le chiffre"
    );
}

/// **Ce qui existe sans être affiché nulle part.**
///
/// C'est la moitié de la raison d'être de la carte : « constater d'un coup d'œil
/// qu'une chose existe sans être affichée nulle part ».
#[tokio::test]
async fn un_sujet_qui_n_apparait_nulle_part_est_montre_comme_orphelin() {
    let (db, p) = monde().await;
    suj(&db, "branches", "Branches").await;
    vue::declarer(&db, &brute("branches", "liste", 1)).await.unwrap();
    ctxl::poser_composant(&db, "git", "etat", "branches", 0, None).await.unwrap();

    // Déclaré, montrable, mais rangé nulle part.
    suj(&db, "oublie", "Le sujet oublié").await;
    vue::declarer(&db, &brute("oublie", "table-oublie", 1)).await.unwrap();

    let c = carte::du_projet(&db, p, Moment::CoupDOeil, &[]).await.unwrap();

    assert_eq!(c.orphelins, vec!["oublie".to_string()]);
    let noeud = c.noeud("sujet:oublie").unwrap();
    assert!(noeud.orphelin);
    assert_eq!(noeud.degres, None, "un orphelin n'a pas de distance : il n'a pas de chemin");
    assert_eq!(noeud.libelle, "Le sujet oublié");
}

/// **Le cran est porté par le nœud** : ce qui est au plancher figure sur la
/// carte, simplement moins visible.
///
/// La carte ne distingue pas par la présence mais par le cran — c'est tout
/// l'objet de l'échelle de dégradation.
#[tokio::test]
async fn ce_qui_est_au_plancher_figure_quand_meme() {
    let (db, p) = monde().await;
    // Assez de sujets coûteux pour que le budget fasse descendre les derniers.
    for i in 0..6 {
        let code = format!("s{i}");
        suj(&db, &code, &format!("Sujet {i}")).await;
        vue::declarer(&db, &brute(&code, &format!("v-{code}"), 3)).await.unwrap();
        ctxl::poser_composant(&db, "git", "etat", &code, i, None).await.unwrap();
    }

    let c = carte::du_projet(&db, p, Moment::CoupDOeil, &[]).await.unwrap();
    let sujets = c.du_genre(Genre::Sujet);
    assert_eq!(sujets.len(), 6, "les six sont sur la carte");

    let au_plancher: Vec<&&solo_core::carte::Noeud> = sujets
        .iter()
        .filter(|n| n.cran == Some(Cran::Mention))
        .collect();
    assert!(
        !au_plancher.is_empty(),
        "certains ont dû descendre : le budget est de 12 pour 18 déclarés"
    );
    assert!(
        sujets.iter().all(|n| !n.orphelin),
        "descendu au plancher n'est pas orphelin : la nuance est le sujet même de \
         l'échelle de dégradation"
    );
}

/// **L'arête vers le brut est une arête de la carte**, distincte de
/// l'appartenance.
#[tokio::test]
async fn l_arete_vers_le_brut_apparait_comme_telle() {
    let (db, p) = monde().await;
    suj(&db, "resume", "Résumé").await;
    suj(&db, "detail", "Détail").await;

    vue::declarer(&db, &brute("detail", "table-detail", 2)).await.unwrap();
    vue::declarer(
        &db,
        &NouvelleVue {
            genre: "explication".into(),
            synthese: true,
            cible_brut: Some("table-detail".into()),
            ..brute("resume", "texte", 1)
        },
    )
    .await
    .unwrap();
    ctxl::poser_composant(&db, "git", "etat", "resume", 0, None).await.unwrap();

    let c = carte::du_projet(&db, p, Moment::CoupDOeil, &[]).await.unwrap();

    let vers_brut: Vec<&solo_core::carte::Arete> =
        c.aretes.iter().filter(|a| a.lien == Lien::VersLeBrut).collect();
    assert_eq!(vers_brut.len(), 1);
    assert_eq!(vers_brut[0].de, "sujet:resume");
    assert_eq!(vers_brut[0].vers, "sujet:detail");

    // Et le sujet brut, atteignable seulement par là, figure avec sa distance.
    let detail = c.noeud("sujet:detail").unwrap();
    assert_eq!(detail.degres, Some(3), "deux gestes + l'ouverture de la source");
    assert!(!detail.orphelin, "atteignable n'est pas orphelin");
}

/// Rien n'est hors de portée dans une base écrite par l'API.
#[tokio::test]
async fn la_carte_ne_signale_aucun_depassement() {
    let (db, p) = monde().await;
    suj(&db, "branches", "Branches").await;
    vue::declarer(&db, &brute("branches", "liste", 1)).await.unwrap();
    ctxl::poser_composant(&db, "git", "etat", "branches", 0, None).await.unwrap();

    let c = carte::du_projet(&db, p, Moment::CoupDOeil, &[]).await.unwrap();
    assert!(c.hors_portee.is_empty());
}

/// Les identifiants de nœuds sont **stables** d'une ouverture à l'autre.
///
/// Sans ça, un rendu de graphe redessinerait tout à chaque rafraîchissement, et
/// le déterminisme exigé par l'idéation ne se verrait pas à l'écran même s'il
/// était vrai dans les données.
#[tokio::test]
async fn les_identifiants_sont_stables() {
    let (db, p) = monde().await;
    suj(&db, "branches", "Branches").await;
    vue::declarer(&db, &brute("branches", "liste", 1)).await.unwrap();
    ctxl::poser_composant(&db, "git", "etat", "branches", 0, None).await.unwrap();

    let premiere: Vec<String> = carte::du_projet(&db, p, Moment::CoupDOeil, &[])
        .await
        .unwrap()
        .noeuds
        .into_iter()
        .map(|n| n.id)
        .collect();

    for _ in 0..3 {
        let suivante: Vec<String> = carte::du_projet(&db, p, Moment::CoupDOeil, &[])
            .await
            .unwrap()
            .noeuds
            .into_iter()
            .map(|n| n.id)
            .collect();
        assert_eq!(suivante, premiere);
    }
}

/// **Test structurel** — la carte n'écrit rien.
///
/// « Elle montre — elle ne déplace rien, ne déclare rien, ne retire rien. » Une
/// carte qui réorganiserait serait la sélection qui redessine l'interface, en
/// plus visible.
#[test]
fn la_carte_n_ecrit_jamais() {
    let source = include_str!("../src/carte.rs");
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    for ecriture in ["INSERT", "UPDATE", "DELETE", "declarer(", "poser_composant"] {
        assert!(
            !code.contains(ecriture),
            "`{ecriture}` dans carte.rs : la carte montre, elle ne réorganise pas"
        );
    }
}

/// **Test structurel** — aucun placement n'est calculé dans le cœur.
///
/// Le cœur rend la structure, le client la dispose. Un placement calculé ici
/// devrait l'être par simulation ou par heuristique, et donnerait deux dessins
/// pour deux ouvertures — ce que l'idéation interdit, et ce qui a fait écarter
/// les layouts force-directed à l'étape 8.
#[test]
fn aucun_placement_n_est_calcule_dans_le_coeur() {
    let source = include_str!("../src/carte.rs");
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    for placement in ["pub x", "pub y", "position", "coordonnee", "layout", "rand"] {
        assert!(
            !code.contains(placement),
            "`{placement}` : le placement appartient au client, avec un layout \
             hiérarchique déterministe"
        );
    }
}
