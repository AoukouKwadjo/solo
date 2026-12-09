//! Test de session **S67** — idéation `intrafassage`, tâches
//! `intra-arete-vers-le-brut` et `intra-distance-bornee`.
//!
//! « Ce qui distingue une bonne organisation n'est pas l'existence du chemin
//! mais **sa longueur**. »
//!
//! Le moment décisif : toute donnée est atteignable en un nombre **borné** de
//! gestes — et vérifié à l'écriture, pas à l'usage.

use solo_core::contexte_global::{self as ctxg, NouveauModule};
use solo_core::contexte_local::{self as ctxl, NouvellePage};
use solo_core::db::{self, Db};
use solo_core::distance::{self, DEGRES_MAX, GESTES_SQUELETTE};
use solo_core::graphe;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::sujet::{self, NouveauSujet};
use solo_core::vue::{self, NouvelleVue};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn monde() -> (Db, i64) {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s67_db_{}_{n}_{}",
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
            probleme: "voir l'état du dépôt sans client git".into(),
        },
    )
    .await
    .unwrap();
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
            nom: "Distance".into(),
            chemin: format!("/tmp/s67p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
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

fn brute(sujet_code: &str, cible: &str) -> NouvelleVue {
    NouvelleVue {
        sujet_code: sujet_code.into(),
        genre: "tableau".into(),
        cible: cible.into(),
        cout_rendu: 0,
        cout_attention: 2,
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

fn synthese(sujet_code: &str, cible: &str, vers: Option<&str>) -> NouvelleVue {
    NouvelleVue {
        genre: "explication".into(),
        synthese: true,
        cible_brut: vers.map(str::to_string),
        ..brute(sujet_code, cible)
    }
}

/* ── intra-arete-vers-le-brut ────────────────────────────────────────────── */

/// **Le refus qui porte la tâche** : une synthèse qui ne mène nulle part.
///
/// « Une visualisation sans retour au brut est **pire** qu'un tableau brut, parce
/// qu'elle ment avec assurance. »
#[tokio::test]
async fn une_synthese_sans_arete_est_refusee() {
    let (db, _) = monde().await;
    suj(&db, "stack").await;

    let message = vue::declarer(&db, &synthese("stack", "texte", None))
        .await
        .unwrap_err()
        .to_string();

    assert!(message.contains("ne mène nulle part"), "{message}");
    assert!(
        message.contains("on conclut à tort que la donnée n'existe pas"),
        "le refus doit dire le vrai danger, pas seulement qu'il manque un champ : \
         {message}"
    );
}

/// Une arête vers une vue **inexistante** est refusée aussi.
///
/// Elle est pire que pas d'arête : elle promet un retour à la source qui
/// n'arrivera jamais.
#[tokio::test]
async fn une_arete_vers_une_vue_inexistante_est_refusee() {
    let (db, _) = monde().await;
    suj(&db, "stack").await;

    let message = vue::declarer(&db, &synthese("stack", "texte", Some("fantome")))
        .await
        .unwrap_err()
        .to_string();
    assert!(message.contains("n'est déclarée nulle part"), "{message}");
}

/// Une synthèse qui se désigne elle-même comme sa source est refusée.
#[tokio::test]
async fn une_synthese_ne_peut_pas_etre_sa_propre_source() {
    let (db, _) = monde().await;
    suj(&db, "stack").await;
    let message = vue::declarer(&db, &synthese("stack", "texte", Some("texte")))
        .await
        .unwrap_err()
        .to_string();
    assert!(message.contains("se désigne elle-même"), "{message}");
}

/// Avec sa source déclarée, la synthèse passe.
#[tokio::test]
async fn une_synthese_qui_mene_a_sa_source_passe() {
    let (db, _) = monde().await;
    suj(&db, "stack").await;
    vue::declarer(&db, &brute("stack", "table")).await.unwrap();
    let v = vue::declarer(&db, &synthese("stack", "texte", Some("table")))
        .await
        .unwrap();
    assert!(v.synthese);
    assert_eq!(v.cible_brut.as_deref(), Some("table"));
}

/// Une vue **qui n'est pas une synthèse** n'a rien à déclarer : la règle ne
/// s'applique qu'à ce qui résume.
#[tokio::test]
async fn une_vue_brute_n_a_aucune_arete_a_declarer() {
    let (db, _) = monde().await;
    suj(&db, "stack").await;
    let v = vue::declarer(&db, &brute("stack", "table")).await.unwrap();
    assert!(!v.synthese);
    assert_eq!(v.cible_brut, None);
}

/* ── intra-distance-bornee ───────────────────────────────────────────────── */

/// Un sujet posé dans une page est à **deux gestes** : le module, puis la page.
#[tokio::test]
async fn un_sujet_pose_dans_une_page_est_a_deux_gestes() {
    let (db, p) = monde().await;
    suj(&db, "branches").await;
    vue::declarer(&db, &brute("branches", "liste")).await.unwrap();
    ctxl::poser_composant(&db, "git", "etat", "branches", 0, None).await.unwrap();

    let mesures = distance::mesurer(&db, p).await.unwrap();
    assert_eq!(mesures.len(), 1);
    assert_eq!(mesures[0].degres, GESTES_SQUELETTE);
    assert!(mesures[0].tient());
    assert_eq!(
        mesures[0].chemin,
        vec![
            "ouvrir le module « git »".to_string(),
            "ouvrir la page « etat »".to_string()
        ],
        "le chemin doit être lisible : un chiffre seul n'est pas discutable"
    );
}

/// Chaque étage de composition coûte un geste, et **la borne finit par mordre**.
#[tokio::test]
async fn la_composition_consomme_des_gestes_et_la_borne_mord() {
    let (db, p) = monde().await;
    for code in ["bord", "a", "b"] {
        suj(&db, code).await;
    }
    let bord = vue::declarer(&db, &brute("bord", "grille")).await.unwrap();
    vue::declarer(&db, &brute("a", "va")).await.unwrap();
    let va = vue::declarer(&db, &brute("a", "va2")).await.unwrap();
    vue::declarer(&db, &brute("b", "vb")).await.unwrap();

    // Un étage : 2 + 1 = 3, ça tient tout juste.
    graphe::composer_de(&db, &bord.uid, "a", 0, true).await.unwrap();
    ctxl::poser_composant(&db, "git", "etat", "bord", 0, None).await.unwrap();
    let mesures = distance::mesurer(&db, p).await.unwrap();
    let bord_mesure = mesures.iter().find(|m| m.sujet_code == "bord").unwrap();
    assert_eq!(bord_mesure.degres, GESTES_SQUELETTE + 1);
    assert_eq!(DEGRES_MAX, 3);

    // Deux étages : 2 + 2 = 4, **refusé à l'écriture**.
    graphe::composer_de(&db, &va.uid, "b", 0, true).await.unwrap();
    let message = ctxl::poser_composant(&db, "git", "etat", "bord", 0, None)
        .await
        .unwrap_err()
        .to_string();

    assert!(message.contains("4 gestes"), "{message}");
    assert!(
        message.contains("Une donnée enterrée ne se signale pas"),
        "le refus doit dire pourquoi il tombe maintenant plutôt qu'à l'usage : \
         {message}"
    );
    assert!(
        message.contains("Aplatissez la composition"),
        "et il doit dire comment en sortir : {message}"
    );
}

/// **L'arête vers le brut compte dans la distance.**
///
/// La tâche l'exige mot pour mot : « elle doit exister, être déclarée, et
/// **compter dans le calcul de la distance** ». Une source atteignable seulement
/// par une synthèse est un geste plus loin.
#[tokio::test]
async fn l_arete_vers_le_brut_coute_un_geste() {
    let (db, p) = monde().await;
    suj(&db, "resume").await;
    suj(&db, "detail").await;

    vue::declarer(&db, &brute("detail", "table-detail")).await.unwrap();
    vue::declarer(&db, &synthese("resume", "texte", Some("table-detail")))
        .await
        .unwrap();
    ctxl::poser_composant(&db, "git", "etat", "resume", 0, None).await.unwrap();

    let mesures = distance::mesurer(&db, p).await.unwrap();
    let detail = mesures.iter().find(|m| m.sujet_code == "detail").unwrap();

    assert_eq!(detail.degres, GESTES_SQUELETTE + 1);
    assert!(detail.par_le_brut);
    assert!(
        detail.chemin.last().unwrap().contains("forme brute"),
        "le chemin doit nommer le geste : {:?}",
        detail.chemin
    );
    assert!(detail.tient());
}

/// Un sujet placé **deux fois** compte à sa meilleure place.
///
/// C'est ce que « le nombre de gestes qui séparent **n'importe quelle** interface
/// de cette donnée » veut dire : la borne porte sur le plus court chemin, pas sur
/// le plus long.
#[tokio::test]
async fn un_sujet_place_deux_fois_compte_a_sa_meilleure_place() {
    let (db, p) = monde().await;
    for code in ["bord", "detail"] {
        suj(&db, code).await;
    }
    let bord = vue::declarer(&db, &brute("bord", "grille")).await.unwrap();
    vue::declarer(&db, &brute("detail", "table")).await.unwrap();

    graphe::composer_de(&db, &bord.uid, "detail", 0, true).await.unwrap();
    // Enfoui dans une composition…
    ctxl::poser_composant(&db, "git", "etat", "bord", 0, None).await.unwrap();
    // …mais aussi posé directement.
    ctxl::poser_composant(&db, "git", "etat", "detail", 1, None).await.unwrap();

    let mesures = distance::mesurer(&db, p).await.unwrap();
    let detail = mesures.iter().find(|m| m.sujet_code == "detail").unwrap();
    assert_eq!(
        detail.degres, GESTES_SQUELETTE,
        "posé directement, il est à deux gestes malgré l'autre chemin"
    );
}

/// **Rien ne doit être hors de portée** dans une base écrite par l'API.
#[tokio::test]
async fn rien_n_est_hors_de_portee() {
    let (db, p) = monde().await;
    for code in ["a", "b", "c"] {
        suj(&db, code).await;
        vue::declarer(&db, &brute(code, &format!("v-{code}"))).await.unwrap();
        ctxl::poser_composant(&db, "git", "etat", code, 0, None).await.unwrap();
    }
    assert!(distance::hors_portee(&db, p).await.unwrap().is_empty());
}

/// **Test structurel** — la borne est déclarée, jamais dérivée d'un usage.
#[test]
fn la_borne_est_declaree_jamais_mesuree() {
    let source = include_str!("../src/distance.rs");
    assert!(source.contains("pub const DEGRES_MAX: usize = 3;"));
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for derive in ["moyenne", "AVG(", "usage", "frequence", "observ"] {
        assert!(
            !code.contains(derive),
            "`{derive}` : une borne qui suit l'usage finit par accepter ce qu'elle \
             était censée refuser"
        );
    }
}

/// **Test structurel** — le refus tombe bien à l'écriture.
///
/// `poser_composant` doit appeler la garde. Si la vérification n'existait que
/// dans une fonction d'audit, elle ne serait qu'un constat — et un constat
/// arrive toujours trop tard.
#[test]
fn le_refus_est_branche_sur_le_placement() {
    let source = include_str!("../src/contexte_local.rs");
    assert!(
        source.contains("distance::exiger_a_portee"),
        "poser_composant doit refuser à l'écriture, pas seulement constater après"
    );
}
