//! Test de session **S74** — idéation `intrafassage`, tâches
//! `intra-proposition-portee` et `intra-decision-conservee`. **La dernière.**
//!
//! « L'utilisateur tranche, et c'est la seule chose qui modifie le contexte
//! global. […] Un refus non conservé se repose à l'identique : c'est ce qui
//! transforme une bonne idée en harcèlement. »
//!
//! Critère de sortie du thème Évolution, et de l'idéation : **un refus n'est
//! jamais reposé à l'identique**.

use solo_core::contexte_global::{self as ctxg, NouveauModule};
use solo_core::contexte_local::{self as ctxl, NouvellePage};
use solo_core::db::{self, Db};
use solo_core::groupe::{self, NouveauGroupe};
use solo_core::motif;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::proposition::{
    self, ACCEPTEE, PROPOSEE, REFUSEE, REPONSE_GROUPE, REPONSE_NON, REPONSE_PROJET,
};
use solo_core::sollicitation;
use solo_core::usage::{self, Issue, OBSERVATIONS_MIN};
use solo_core::vue::Moment;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Le socle de S23 (pour le concept), un groupe `web` organisé `atelier` puis
/// `depot`, et un projet dedans — avec `depot` ouvert bien plus qu'`atelier`.
/// Aucune page : un seul motif, `module-en-tete`.
async fn monde() -> (Db, i64) {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s74_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let db = db::connect(&dossier.join("solo.db")).await.unwrap();
    // Le concept `organisation-retenue` vient du socle de S23.
    solo_core::socle::amorcer(&db).await.unwrap();

    groupe::declarer(
        &db,
        &NouveauGroupe {
            code: "web".into(),
            nom: "Web".into(),
            ressemblance: "des sites".into(),
            ordre: 0,
        },
    )
    .await
    .unwrap();
    for (i, code) in ["atelier", "depot"].iter().enumerate() {
        ctxg::admettre(
            &db,
            &NouveauModule {
                code: (*code).into(),
                titre: (*code).into(),
                icone: String::new(),
                probleme: "un problème".into(),
            },
        )
        .await
        .unwrap();
        ctxg::organiser(&db, "web", code, i as i64, "").await.unwrap();
    }
    let p = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Proposition".into(),
            chemin: format!("/tmp/s74p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
    groupe::rattacher(&db, "web", p).await.unwrap();

    usage::noter(&db, usage::MODULE, "atelier", Some(p), Issue::Ouvert).await.unwrap();
    for _ in 0..OBSERVATIONS_MIN * 2 {
        usage::noter(&db, usage::MODULE, "depot", Some(p), Issue::Ouvert).await.unwrap();
    }
    (db, p)
}

/// **Une proposition passe par le canal des demandes.**
///
/// Elle est une sollicitation ordinaire : format `choix`, trois options,
/// reportable, réversible. Donc soumise au budget de S40 comme n'importe quelle
/// autre — six par heure, tous projets confondus, et elle ne double personne.
#[tokio::test]
async fn une_proposition_est_une_demande_ordinaire() {
    let (db, p) = monde().await;
    let nouvelles = proposition::proposer_tout(&db, p).await.unwrap();
    assert_eq!(nouvelles.len(), 1);
    let prop = &nouvelles[0];
    assert_eq!(prop.statut, PROPOSEE);
    assert_eq!(prop.portee_proposee, "projet");

    let demande = sollicitation::obtenir(&db, prop.sollicitation_id.unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(demande.concept, proposition::CONCEPT);
    assert_eq!(demande.format, "choix");
    assert!(demande.options.contains(REPONSE_GROUPE));
    assert_eq!(demande.reportable, 1, "reportable : rien n'est perdu");
    assert!(
        demande.libelle.contains("Pour ce projet, ou pour tout le groupe ?"),
        "la portée est posée, pas devinée : {}",
        demande.libelle
    );
}

/// **Elle ne double personne** : proposer deux fois rend la même.
#[tokio::test]
async fn proposer_deux_fois_ne_double_pas() {
    let (db, p) = monde().await;
    let premiere = proposition::proposer_tout(&db, p).await.unwrap();
    let seconde = proposition::proposer_tout(&db, p).await.unwrap();
    assert_eq!(premiere.len(), 1);
    assert!(seconde.is_empty(), "rien de nouveau : la même est déjà en attente");
    assert_eq!(proposition::historique(&db, p).await.unwrap().len(), 1);
}

/// **Le critère de sortie de l'idéation** : un refus n'est jamais reposé à
/// l'identique.
#[tokio::test]
async fn un_refus_n_est_jamais_repose_a_l_identique() {
    let (db, p) = monde().await;
    let prop = proposition::proposer_tout(&db, p).await.unwrap().remove(0);

    let decidee = proposition::decider(&db, prop.id, REPONSE_NON).await.unwrap();
    assert_eq!(decidee.statut, REFUSEE);
    assert!(decidee.decide_le.is_some(), "la date du refus est conservée");
    assert_eq!(decidee.constat, prop.constat, "et le motif qui l'avait autorisé");

    // Le même motif est toujours là — les compteurs n'ont pas bougé.
    assert!(!motif::du_projet(&db, p).await.unwrap().is_empty());
    // Mais il ne produit **plus** de proposition.
    assert!(
        proposition::proposer_tout(&db, p).await.unwrap().is_empty(),
        "la même observation, le même motif, et pourtant aucune nouvelle proposition"
    );
    assert_eq!(
        sollicitation::lister(&db, p, Some(sollicitation::OUVERTE))
            .await
            .unwrap()
            .len(),
        0,
        "aucune demande ouverte : le harcèlement est ce que la tâche supprime"
    );
}

/// Rouvrir un refus est un geste **explicite** — et alors seulement la
/// proposition revient.
#[tokio::test]
async fn rouvrir_un_refus_est_un_geste_explicite() {
    let (db, p) = monde().await;
    let prop = proposition::proposer_tout(&db, p).await.unwrap().remove(0);
    proposition::decider(&db, prop.id, REPONSE_NON).await.unwrap();
    assert!(proposition::proposer_tout(&db, p).await.unwrap().is_empty());

    proposition::rouvrir(&db, prop.id).await.unwrap();
    assert_eq!(proposition::proposer_tout(&db, p).await.unwrap().len(), 1);
}

/// **Accepter pour le groupe est le seul geste qui modifie le contexte
/// global** — et il oublie les résolutions gardées.
#[tokio::test]
async fn accepter_pour_le_groupe_modifie_le_contexte_global() {
    let (db, p) = monde().await;
    // Une résolution gardée, pour vérifier qu'elle est oubliée.
    solo_core::resolution::resoudre_garde(&db, p, "inexistant", Moment::CoupDOeil, &[])
        .await
        .unwrap();
    let avant: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM resolution")
        .fetch_one(&db)
        .await
        .unwrap();

    let prop = proposition::proposer_tout(&db, p).await.unwrap().remove(0);
    assert_eq!(ctxg::organisation(&db, "web").await.unwrap()[0].code, "atelier");

    let decidee = proposition::decider(&db, prop.id, REPONSE_GROUPE).await.unwrap();
    assert_eq!(decidee.statut, ACCEPTEE);
    assert_eq!(decidee.portee_decidee.as_deref(), Some("groupe"));
    assert!(decidee.applique.contains("en tête"), "{}", decidee.applique);

    let organisation = ctxg::organisation(&db, "web").await.unwrap();
    assert_eq!(organisation[0].code, "depot", "le groupe a été réorganisé");
    assert_eq!(
        organisation[0].motif, prop.constat,
        "et l'organisation porte le motif qui a justifié le changement"
    );

    let apres: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM resolution")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(avant >= 0 && apres == 0, "toute résolution gardée est oubliée");
}

/// La portée **décidée** peut différer de la portée **proposée** — et une
/// portée qui n'a pas de sens pour ce motif est refusée avec ce qu'il faut
/// faire.
#[tokio::test]
async fn la_portee_decidee_peut_differer_et_certaines_sont_refusees() {
    let (db, p) = monde().await;
    let prop = proposition::proposer_tout(&db, p).await.unwrap().remove(0);
    assert_eq!(prop.portee_proposee, "projet");

    // L'ordre des modules est décidé par le groupe : « ce projet » n'a pas de sens.
    let message = proposition::decider(&db, prop.id, REPONSE_PROJET)
        .await
        .unwrap_err()
        .to_string();
    assert!(message.contains("décidé par le groupe"), "{message}");
    assert!(message.contains(REPONSE_GROUPE), "le refus dit quoi choisir à la place");
}

/// Décider deux fois est refusé : une décision ne s'écrase pas.
#[tokio::test]
async fn decider_deux_fois_est_refuse() {
    let (db, p) = monde().await;
    let prop = proposition::proposer_tout(&db, p).await.unwrap().remove(0);
    proposition::decider(&db, prop.id, REPONSE_NON).await.unwrap();
    let message = proposition::decider(&db, prop.id, REPONSE_GROUPE)
        .await
        .unwrap_err()
        .to_string();
    assert!(message.contains("déjà"), "{message}");
}

/// **Test structurel** — le motif ne propose pas, la proposition ne détecte pas.
///
/// Qui constate et qui décide sont séparés en deux modules, et chacun ignore
/// l'autre dans un sens : `motif.rs` ne connaît pas `proposition`, et
/// `proposition.rs` ne compte rien.
#[test]
fn qui_constate_et_qui_decide_sont_separes() {
    let motif = include_str!("../src/motif.rs");
    assert!(!motif.contains("proposition::"), "un motif autorise, il ne propose pas");

    let prop = include_str!("../src/proposition.rs");
    let code: String = prop
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!code.contains("usage::noter"), "la proposition ne compte rien");
    assert!(
        code.contains("sollicitation::poser"),
        "elle passe par le canal des demandes, donc par le budget"
    );
    assert!(
        code.contains("resolution::oublier_tout"),
        "accepter est le seul geste qui change le global : il oublie ce qui était gardé"
    );
}

/// **Une seule proposition ouverte à la fois** par projet.
///
/// Une proposition d'organisation par session consomme déjà la moitié du budget
/// d'interruptions (S40). Deux motifs ne font donc pas deux questions : la
/// seconde attend que la première soit tranchée.
#[tokio::test]
async fn une_seule_proposition_ouverte_a_la_fois() {
    let (db, p) = monde().await;
    // Une page jamais ouverte dans `depot`, qui est ouvert : second motif.
    ctxl::declarer_page(
        &db,
        &NouvellePage {
            module_code: "depot".into(),
            code: "a".into(),
            titre: "A".into(),
            ordre: 0,
            projet_id: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(motif::du_projet(&db, p).await.unwrap().len(), 2, "deux motifs");

    let premiere = proposition::proposer_tout(&db, p).await.unwrap();
    assert_eq!(premiere.len(), 1, "mais une seule proposition");
    assert!(proposition::proposer_tout(&db, p).await.unwrap().is_empty());

    proposition::decider(&db, premiere[0].id, REPONSE_NON).await.unwrap();
    let seconde = proposition::proposer_tout(&db, p).await.unwrap();
    assert_eq!(seconde.len(), 1, "la suivante vient quand la première est tranchée");
    assert_ne!(seconde[0].genre_motif, premiere[0].genre_motif);
}
