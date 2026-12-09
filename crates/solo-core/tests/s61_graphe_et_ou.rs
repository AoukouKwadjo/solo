//! Test de session **S61** — idéation `intrafassage`, tâche `intra-graphe-et-ou`.
//!
//! « Résoudre un écran comme un **sous-arbre solution** d'un graphe ET/OU, et
//! non comme un chemin. »
//!
//! Le test central est `un_ecran_se_resout_en_sous_arbre` : un sujet composé
//! rend un arbre, pas une ligne — et son coût est la somme **par dimension** de
//! ses morceaux.

use solo_core::db::{self, Db};
use solo_core::graphe::{self, Irresolu};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::sujet::{self, NouveauSujet};
use solo_core::vue::{self, Moment, NouvelleVue};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s61_db_{}_{n}_{}",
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
            nom: "Graphe".into(),
            chemin: format!("/tmp/s61p-{n}"),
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

async fn v(db: &Db, sujet_code: &str, cible: &str, rendu: i64, attention: i64) -> String {
    vue::declarer(
        db,
        &NouvelleVue {
            sujet_code: sujet_code.into(),
            genre: "visualisation".into(),
            cible: cible.into(),
            cout_rendu: rendu,
            cout_attention: attention,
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

/// **Le moment décisif** : un écran se résout en sous-arbre, pas en chemin.
///
/// `tableau-de-bord` a besoin de `sante` **et** de `taches`. Chacun rouvre un
/// choix — c'est ce qui fait qu'un chemin ne suffit pas.
#[tokio::test]
async fn un_ecran_se_resout_en_sous_arbre() {
    let db = base().await;
    let p = projet(&db).await;
    for code in ["tableau-de-bord", "sante", "taches"] {
        suj(&db, code).await;
    }

    let bord = v(&db, "tableau-de-bord", "grille", 1, 1).await;
    v(&db, "sante", "jauge", 1, 0).await;
    v(&db, "taches", "liste", 0, 2).await;

    graphe::composer_de(&db, &bord, "sante", 0, true).await.unwrap();
    graphe::composer_de(&db, &bord, "taches", 1, true).await.unwrap();

    let r = graphe::resoudre(&db, p, "tableau-de-bord", Moment::CoupDOeil, &[])
        .await
        .unwrap();
    let retenu = r.retenu.expect("un sous-arbre doit être trouvé");

    assert_eq!(retenu.morceaux.len(), 2, "un nœud ET garde tous ses morceaux");
    assert_eq!(
        retenu.cibles(),
        vec!["grille", "jauge", "liste"],
        "les cibles sortent dans l'ordre déclaré"
    );
    assert_eq!(retenu.taille(), 3);
    assert!(!r.tronque);
}

/// **La somme est par dimension, jamais entre les dimensions.**
///
/// C'est la précision apportée par `intra-ordre-partage`, et c'est elle qui rend
/// le calcul possible. Le type `Couts` n'offre d'ailleurs aucune méthode qui
/// rendrait un total.
#[tokio::test]
async fn le_cout_d_un_noeud_et_se_somme_par_dimension() {
    let db = base().await;
    let p = projet(&db).await;
    for code in ["bord", "a", "b"] {
        suj(&db, code).await;
    }

    let bord = v(&db, "bord", "grille", 1, 1).await;
    v(&db, "a", "va", 2, 0).await;
    v(&db, "b", "vb", 0, 3).await;
    graphe::composer_de(&db, &bord, "a", 0, true).await.unwrap();
    graphe::composer_de(&db, &bord, "b", 1, true).await.unwrap();

    let retenu = graphe::resoudre(&db, p, "bord", Moment::CoupDOeil, &[])
        .await
        .unwrap()
        .retenu
        .unwrap();

    assert_eq!(retenu.couts.rendu, 1 + 2 + 0, "propre + enfants, dimension rendu");
    assert_eq!(
        retenu.couts.attention,
        1 + 0 + 3,
        "propre + enfants, dimension attention — et jamais mélangées"
    );
}

/// **Un nœud OU retient une seule branche**, la meilleure au moment donné.
#[tokio::test]
async fn un_noeud_ou_retient_une_seule_branche() {
    let db = base().await;
    let p = projet(&db).await;
    suj(&db, "stack").await;
    v(&db, "stack", "carte", 3, 1).await;
    v(&db, "stack", "table", 0, 3).await;

    let coup = graphe::resoudre(&db, p, "stack", Moment::CoupDOeil, &[])
        .await
        .unwrap()
        .retenu
        .unwrap();
    assert_eq!(coup.vue.cible, "carte");
    assert!(coup.morceaux.is_empty(), "une vue sans membre est une feuille");

    let examen = graphe::resoudre(&db, p, "stack", Moment::Examen, &[])
        .await
        .unwrap()
        .retenu
        .unwrap();
    assert_eq!(examen.vue.cible, "table", "le moment change la branche retenue");
}

/// Une vue à qui il manque un morceau **obligatoire** est irréalisable — et
/// c'est une autre vue du même sujet qui est retenue.
///
/// Ce n'est pas un retour arrière : c'est un candidat éliminé parce qu'il lui
/// manque un morceau, pas parce qu'un autre était meilleur. Le calcul reste
/// linéaire.
#[tokio::test]
async fn une_vue_composee_incomplete_cede_la_place() {
    let db = base().await;
    let p = projet(&db).await;
    for code in ["bord", "absent"] {
        suj(&db, code).await;
    }

    // La meilleure au coup d'œil, mais elle a besoin d'un sujet sans vue.
    let riche = v(&db, "bord", "grille-riche", 0, 0).await;
    graphe::composer_de(&db, &riche, "absent", 0, true).await.unwrap();
    // Une repli, plus chère, mais complète.
    v(&db, "bord", "grille-simple", 2, 2).await;

    let r = graphe::resoudre(&db, p, "bord", Moment::CoupDOeil, &[]).await.unwrap();
    let retenu = r.retenu.expect("la vue de repli doit être retenue");
    assert_eq!(retenu.vue.cible, "grille-simple");
    assert!(
        r.irresolus.iter().any(|(s, i)| s == "absent" && *i == Irresolu::AucuneVue),
        "le sujet manquant est nommé, pas tu : {:?}",
        r.irresolus
    );
}

/// Un morceau **facultatif** absent ne fait pas tomber la vue — elle se rend
/// sans lui, et le dit.
#[tokio::test]
async fn un_morceau_facultatif_absent_ne_fait_pas_tomber_la_vue() {
    let db = base().await;
    let p = projet(&db).await;
    for code in ["bord", "bonus"] {
        suj(&db, code).await;
    }
    let bord = v(&db, "bord", "grille", 1, 1).await;
    graphe::composer_de(&db, &bord, "bonus", 0, false).await.unwrap();

    let retenu = graphe::resoudre(&db, p, "bord", Moment::CoupDOeil, &[])
        .await
        .unwrap()
        .retenu
        .unwrap();
    assert_eq!(retenu.vue.cible, "grille");
    assert_eq!(
        retenu.morceaux_absents,
        vec!["bonus".to_string()],
        "ce qui manque est nommé — rien n'est masqué"
    );
}

/// **Le cycle est refusé à l'écriture**, comme la composition de recettes (S25).
#[tokio::test]
async fn un_cycle_est_refuse_a_l_ecriture() {
    let db = base().await;
    for code in ["a", "b"] {
        suj(&db, code).await;
    }
    let va = v(&db, "a", "va", 1, 1).await;
    let vb = v(&db, "b", "vb", 1, 1).await;

    graphe::composer_de(&db, &va, "b", 0, true).await.unwrap();
    let message = graphe::composer_de(&db, &vb, "a", 0, true)
        .await
        .unwrap_err()
        .to_string();

    assert!(message.contains("cycle refusé"), "{message}");
    assert!(
        message.contains("a") && message.contains("→"),
        "le refus doit montrer la boucle : {message}"
    );
}

/// Le cas le plus direct : une vue qui a besoin de son propre sujet.
#[tokio::test]
async fn une_vue_ne_peut_pas_avoir_besoin_d_elle_meme() {
    let db = base().await;
    suj(&db, "a").await;
    let va = v(&db, "a", "va", 1, 1).await;
    let message = graphe::composer_de(&db, &va, "a", 0, true)
        .await
        .unwrap_err()
        .to_string();
    assert!(message.contains("cycle refusé"), "{message}");
}

/// La borne de **profondeur** est celle de `archi-escalier-garde`, pas une
/// nouvelle — et un plan tronqué **le dit** (S24).
#[tokio::test]
async fn la_profondeur_est_bornee_et_la_troncature_se_dit() {
    let db = base().await;
    let p = projet(&db).await;
    let codes = ["n0", "n1", "n2", "n3", "n4", "n5"];
    for code in codes {
        suj(&db, code).await;
    }
    let mut precedente: Option<String> = None;
    for code in codes {
        let uid = v(&db, code, &format!("c-{code}"), 0, 0).await;
        if let Some(parent) = precedente {
            graphe::composer_de(&db, &parent, code, 0, true).await.unwrap();
        }
        precedente = Some(uid);
    }

    let r = graphe::resoudre(&db, p, "n0", Moment::CoupDOeil, &[]).await.unwrap();
    assert!(r.tronque, "une chaîne plus longue que la borne doit être signalée");
    assert!(
        r.irresolus
            .iter()
            .any(|(_, i)| matches!(i, Irresolu::TropProfond(3))),
        "la borne annoncée est celle de PROFONDEUR_MAX : {:?}",
        r.irresolus
    );
}

/// **Test structurel** — aucune borne n'est réécrite ici.
///
/// L'idéation demande d'hériter des bornes existantes. Une seconde constante
/// divergerait de la première exactement comme une seconde règle d'ordre.
#[test]
fn les_bornes_sont_heritees_et_non_reecrites() {
    let source = include_str!("../src/graphe.rs");
    assert!(
        source.contains("use crate::fournisseur::{PROFONDEUR_MAX, RESOLUTIONS_MAX}"),
        "les bornes doivent venir de fournisseur"
    );
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for invente in [
        "const PROFONDEUR",
        "const RESOLUTIONS",
        "const ETAGES",
        "const MAX_",
    ] {
        assert!(
            !code.contains(invente),
            "`{invente}` : une seconde borne divergerait de la première"
        );
    }
}

/// **Test structurel** — le coût n'offre aucun total.
///
/// `Couts` n'a que `plus`, qui somme dimension par dimension. Aucune méthode ne
/// rend un nombre unique : l'interdiction devient impossible à enfreindre par
/// distraction, pas seulement interdite par un commentaire.
#[test]
fn le_cout_n_offre_aucun_total() {
    let source = include_str!("../src/graphe.rs");
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for somme in [
        "rendu + self.attention",
        "attention + self.rendu",
        "fn total",
        "fn somme(",
    ] {
        assert!(
            !code.contains(somme),
            "`{somme}` additionnerait les deux dimensions entre elles"
        );
    }
}

/// Le résultat est **déterministe** : dix résolutions, un seul arbre.
#[tokio::test]
async fn la_resolution_est_deterministe() {
    let db = base().await;
    let p = projet(&db).await;
    for code in ["bord", "a", "b", "c"] {
        suj(&db, code).await;
    }
    let bord = v(&db, "bord", "grille", 1, 1).await;
    for code in ["a", "b", "c"] {
        v(&db, code, &format!("v-{code}"), 1, 1).await;
        graphe::composer_de(&db, &bord, code, 0, true).await.unwrap();
    }

    let attendu: Vec<String> = graphe::resoudre(&db, p, "bord", Moment::CoupDOeil, &[])
        .await
        .unwrap()
        .retenu
        .unwrap()
        .cibles()
        .iter()
        .map(|s| s.to_string())
        .collect();

    for _ in 0..10 {
        let obtenu: Vec<String> = graphe::resoudre(&db, p, "bord", Moment::CoupDOeil, &[])
            .await
            .unwrap()
            .retenu
            .unwrap()
            .cibles()
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(obtenu, attendu, "même contexte, même écran — toujours");
    }
}

/// Un sujet sans aucune vue est **irrésolu et nommé**, pas silencieux.
#[tokio::test]
async fn un_sujet_sans_vue_est_nomme() {
    let db = base().await;
    let p = projet(&db).await;
    suj(&db, "orphelin").await;

    let r = graphe::resoudre(&db, p, "orphelin", Moment::CoupDOeil, &[]).await.unwrap();
    assert!(r.retenu.is_none());
    assert_eq!(r.irresolus, vec![("orphelin".to_string(), Irresolu::AucuneVue)]);
}
