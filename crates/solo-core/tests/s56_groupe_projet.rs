//! Test de session **S56** — idéation `intrafassage`, tâche `intra-groupe-projet`.
//!
//! « L'ensemble de projets qui se ressemblent assez pour partager une
//! organisation. […] Le groupe **se déclare**, il ne se devine pas. »
//!
//! Trois choses à prouver, dans l'ordre de leur importance :
//!
//! 1. un projet n'a **qu'un** groupe — sinon il aurait deux organisations ;
//! 2. un groupe **dit ce qui rassemble** ses projets, ou il est refusé ;
//! 3. rien, dans le module, ne **déduit** un groupe d'une autre donnée.

use solo_core::db::{self, Db};
use solo_core::groupe::{self, NouveauGroupe};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s56_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db, nom: &str) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: nom.into(),
            chemin: format!("/tmp/s56p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

fn nouveau(code: &str, ressemblance: &str) -> NouveauGroupe {
    NouveauGroupe {
        code: code.into(),
        nom: code.into(),
        ressemblance: ressemblance.into(),
        ordre: 0,
    }
}

/// La règle qui porte tout le reste : **un projet, un groupe**.
///
/// Elle est tenue par un index UNIQUE, donc par le schéma. Rattacher à un second
/// groupe ne double pas l'appartenance : ça **déplace**, et c'est le geste
/// courant — on ne veut pas obliger à détacher avant de ranger ailleurs.
#[tokio::test]
async fn un_projet_n_appartient_qu_a_un_groupe() {
    let db = base().await;
    groupe::declarer(&db, &nouveau("web", "des sites en Laravel"))
        .await
        .unwrap();
    groupe::declarer(&db, &nouveau("mobile", "des applications Expo"))
        .await
        .unwrap();

    let p = projet(&db, "Vitrine").await;
    groupe::rattacher(&db, "web", p).await.unwrap();
    assert_eq!(groupe::du_projet(&db, p).await.unwrap().unwrap().code, "web");

    // Le rattacher ailleurs le **déplace**, il ne l'ajoute pas.
    groupe::rattacher(&db, "mobile", p).await.unwrap();
    assert_eq!(
        groupe::du_projet(&db, p).await.unwrap().unwrap().code,
        "mobile",
        "un second rattachement doit déplacer le projet"
    );
    assert!(
        groupe::membres(&db, "web").await.unwrap().is_empty(),
        "le projet ne peut pas rester membre de son ancien groupe : deux groupes \
         voudraient dire deux contextes globaux, donc deux organisations"
    );
}

/// Un groupe qui ne sait pas dire ce qui rassemble ses projets est refusé —
/// **à l'écriture**, comme un concept inconnu (S15) ou un quota franchi (S54).
///
/// Sans ce critère, aucune organisation ne peut être jugée juste ou fausse : on
/// ne saurait même pas ce qu'elle est censée servir.
#[tokio::test]
async fn un_groupe_sans_ressemblance_est_refuse() {
    let db = base().await;
    let erreur = groupe::declarer(&db, &nouveau("fourre-tout", "   "))
        .await
        .unwrap_err();
    let message = erreur.to_string();
    assert!(
        message.contains("rassemble"),
        "le refus doit dire ce qui manque, pas seulement échouer : {message}"
    );

    assert!(
        groupe::lister(&db).await.unwrap().is_empty(),
        "un groupe refusé ne doit rien laisser derrière lui"
    );
}

/// Redéclarer corrige, ça ne duplique pas — et ça ne perd pas les membres.
///
/// C'est la même politique que le registre (S8) et le socle (S23) : redéclarer,
/// c'est vouloir de nouveau. Une organisation qui perdrait ses membres à chaque
/// correction de libellé ne serait pas une organisation stable.
#[tokio::test]
async fn redeclarer_corrige_sans_perdre_les_membres() {
    let db = base().await;
    groupe::declarer(&db, &nouveau("web", "des sites"))
        .await
        .unwrap();
    let p = projet(&db, "Vitrine").await;
    groupe::rattacher(&db, "web", p).await.unwrap();

    groupe::declarer(&db, &nouveau("web", "des sites en Laravel, back inclus"))
        .await
        .unwrap();

    assert_eq!(groupe::lister(&db).await.unwrap().len(), 1);
    assert_eq!(
        groupe::par_code(&db, "web").await.unwrap().unwrap().ressemblance,
        "des sites en Laravel, back inclus"
    );
    assert_eq!(
        groupe::membres(&db, "web").await.unwrap(),
        vec![p],
        "corriger la description d'un groupe ne doit pas le vider"
    );
}

/// Un projet sans groupe est un état **légitime**, pas une erreur.
///
/// C'est même l'état de départ des 43 projets du dépôt. Le socle de présentation
/// (`intra-socle-presentation`) est ce qui leur donnera un écran utilisable ;
/// jusque-là, `du_projet` répond `None` sans se plaindre.
#[tokio::test]
async fn un_projet_sans_groupe_est_un_etat_normal() {
    let db = base().await;
    let p = projet(&db, "Isolé").await;
    assert!(groupe::du_projet(&db, p).await.unwrap().is_none());

    groupe::declarer(&db, &nouveau("web", "des sites"))
        .await
        .unwrap();
    groupe::rattacher(&db, "web", p).await.unwrap();
    groupe::detacher(&db, p).await.unwrap();
    assert!(
        groupe::du_projet(&db, p).await.unwrap().is_none(),
        "sortir d'un groupe doit être possible sans en rejoindre un autre"
    );
}

/// Ranger dans un groupe inexistant est refusé, avec ce qu'il faut faire.
#[tokio::test]
async fn ranger_dans_un_groupe_inconnu_est_refuse() {
    let db = base().await;
    let p = projet(&db, "Vitrine").await;
    let message = groupe::rattacher(&db, "inexistant", p)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("déclarez-le"),
        "le refus doit dire quoi faire : {message}"
    );
}

/// **Test structurel** — le module ne déduit aucun groupe.
///
/// C'est le cœur de la tâche : « le déduire d'un type de projet ou d'une
/// étiquette reviendrait à faire dépendre l'organisation d'une donnée qui change
/// pour d'autres raisons ». La tentation est concrète — les projets ont déjà des
/// tags et un type, et en tirer des groupes prendrait dix lignes.
///
/// Le test lit la source et refuse toute jointure vers ces tables.
#[test]
fn aucune_deduction_depuis_un_tag_ou_un_type() {
    let source = include_str!("../src/groupe.rs");

    // On ne cherche que dans le SQL : les commentaires du module *parlent* de
    // tags, justement pour expliquer pourquoi il n'y en a pas.
    let sql: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    for interdit in ["projet_tag", "tag", "dossier", "projet.type", "type_projet"] {
        assert!(
            !sql.contains(interdit),
            "`{interdit}` apparaît dans le SQL de groupe.rs : un groupe se déclare, \
             il ne se déduit pas d'une donnée qui change pour d'autres raisons"
        );
    }

    for devine in ["fn deviner", "fn proposer", "fn suggerer", "fn inferer"] {
        assert!(
            !source.contains(devine),
            "`{devine}` existe : le groupe n'a aucune fonction de déduction"
        );
    }
}

/// La liste d'écran donne les groupes **et** leurs membres en une passe.
#[tokio::test]
async fn la_liste_porte_les_membres() {
    let db = base().await;
    groupe::declarer(&db, &nouveau("web", "des sites")).await.unwrap();
    groupe::declarer(&db, &nouveau("outil", "des CLI")).await.unwrap();

    let a = projet(&db, "Vitrine").await;
    let b = projet(&db, "Boutique").await;
    let c = projet(&db, "Solo").await;
    groupe::rattacher(&db, "web", a).await.unwrap();
    groupe::rattacher(&db, "web", b).await.unwrap();
    groupe::rattacher(&db, "outil", c).await.unwrap();

    let liste = groupe::lister_avec_membres(&db).await.unwrap();
    assert_eq!(liste.len(), 2);
    let web = liste.iter().find(|g| g.groupe.code == "web").unwrap();
    assert_eq!(web.projet_ids.len(), 2);
    let outil = liste.iter().find(|g| g.groupe.code == "outil").unwrap();
    assert_eq!(outil.projet_ids, vec![c]);
}
