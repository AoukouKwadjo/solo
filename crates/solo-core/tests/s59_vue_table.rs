//! Test de session **S59** — idéation `intrafassage`, tâche `intra-vue-table`.
//!
//! « Déclarer, pour un sujet, quelles vues savent le montrer. […] **C'est la
//! pièce centrale de l'idéation. Tout ce qui suit la suppose.** »
//!
//! Le test qui justifie la tâche est le premier : une même information a deux
//! représentations déclarées, et en ajouter une troisième ne recompile rien.

use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::sujet::{self, NouveauSujet};
use solo_core::vue::{self, NouvelleVue};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s59_db_{}_{n}_{}",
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
            nom: "Vues".into(),
            chemin: format!("/tmp/s59p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

/// Un sujet prêt à recevoir des vues.
async fn sujet_stack(db: &Db) {
    registre::definir(
        db,
        &NouvelleEntree {
            registre: sujet::REGISTRE_GENRE.into(),
            code: "valeur-de-concept".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    sujet::declarer(
        db,
        &NouveauSujet {
            genre: "valeur-de-concept".into(),
            code: "stack".into(),
            libelle: "Stack technique".into(),
            description: String::new(),
        },
    )
    .await
    .unwrap();
}

fn vue(genre: &str, cible: &str, rendu: i64, attention: i64) -> NouvelleVue {
    NouvelleVue {
        sujet_code: "stack".into(),
        genre: genre.into(),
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
    }
}

/// **Le moment décisif du thème** : une même chose a deux représentations
/// déclarées, et en ajouter une est une ligne en base.
#[tokio::test]
async fn une_meme_chose_a_deux_representations_declarees() {
    let db = base().await;
    sujet_stack(&db).await;
    let p = projet(&db).await;

    vue::declarer(&db, &vue("tableau", "tableau-dense", 1, 3)).await.unwrap();
    vue::declarer(&db, &vue("visualisation", "carte-graphe", 3, 1)).await.unwrap();

    let vues = vue::pour_sujet(&db, p, "stack").await.unwrap();
    assert_eq!(vues.len(), 2, "le même sujet, deux façons de le montrer");

    // Une troisième : toujours zéro recompilation.
    vue::declarer(&db, &vue("mention", "badge", 0, 0)).await.unwrap();
    assert_eq!(vue::pour_sujet(&db, p, "stack").await.unwrap().len(), 3);
}

/// **Le refus qui compte.** Une vue pour un sujet non déclaré est refusée à
/// l'écriture — sinon elle ne montrerait rien, sans erreur (leçon de S10).
#[tokio::test]
async fn une_vue_sur_un_sujet_inconnu_est_refusee() {
    let db = base().await;
    sujet_stack(&db).await;

    let mut fautive = vue("tableau", "tableau-dense", 1, 3);
    fautive.sujet_code = "stak".into();
    let message = vue::declarer(&db, &fautive).await.unwrap_err().to_string();

    assert!(message.contains("sujet inconnu"), "{message}");
    let p = projet(&db).await;
    assert!(vue::pour_sujet(&db, p, "stak").await.unwrap().is_empty());
}

/// Un genre de vue hors registre est refusé, avec la liste des genres connus.
///
/// Les cinq genres de départ sont semés par la migration — le registre reste
/// ouvert, mais il n'est pas vide, ce qui rend le message utile dès le premier
/// jour.
#[tokio::test]
async fn un_genre_de_vue_inconnu_est_refuse() {
    let db = base().await;
    sujet_stack(&db).await;

    let message = vue::declarer(&db, &vue("hologramme", "x", 1, 1))
        .await
        .unwrap_err()
        .to_string();
    assert!(message.contains("genre de vue inconnu"), "{message}");
    for connu in ["mention", "tableau", "visualisation"] {
        assert!(
            message.contains(connu),
            "le refus doit nommer les genres connus, il manque « {connu} » : {message}"
        );
    }
}

/// Les coûts sont bornés à l'échelle 0..3, et le refus **dit pourquoi cette
/// échelle-là**.
///
/// C'est la même que celle des voies, et ce n'est pas cosmétique : c'est ce qui
/// permettra de classer les vues avec `fournisseur::ordre_couts` sans en écrire
/// de copie (`intra-ordre-partage`).
#[tokio::test]
async fn les_couts_restent_sur_l_echelle_des_voies() {
    let db = base().await;
    sujet_stack(&db).await;

    let message = vue::declarer(&db, &vue("tableau", "t", 7, 1))
        .await
        .unwrap_err()
        .to_string();
    assert!(message.contains("0..3"), "{message}");
    assert!(
        message.contains("même que celle des voies"),
        "le refus doit dire pourquoi l'échelle est celle-là : {message}"
    );
}

/// **La cascade de portées**, reprise telle quelle de S23.
///
/// À genre égal, la vue du projet masque celle du socle **pour ce projet-là**.
/// Elle ne l'efface pas : un autre projet continue de voir celle du socle.
#[tokio::test]
async fn une_vue_de_projet_masque_celle_du_socle_a_genre_egal() {
    let db = base().await;
    sujet_stack(&db).await;
    let a = projet(&db).await;
    let b = projet(&db).await;

    vue::declarer(&db, &vue("visualisation", "carte-graphe", 3, 1)).await.unwrap();

    let mut propre = vue("visualisation", "carte-maison", 2, 1);
    propre.projet_id = Some(a);
    vue::declarer(&db, &propre).await.unwrap();

    let vues_a = vue::pour_sujet(&db, a, "stack").await.unwrap();
    assert_eq!(vues_a.len(), 1, "à genre égal, le projet masque le socle");
    assert_eq!(vues_a[0].cible, "carte-maison");

    let vues_b = vue::pour_sujet(&db, b, "stack").await.unwrap();
    assert_eq!(vues_b.len(), 1, "le socle reste valable pour les autres projets");
    assert_eq!(vues_b[0].cible, "carte-graphe");
}

/// Masquer n'est pas passer devant : une vue de projet d'un **autre** genre
/// s'ajoute au lieu de remplacer.
#[tokio::test]
async fn une_vue_de_projet_d_un_autre_genre_s_ajoute() {
    let db = base().await;
    sujet_stack(&db).await;
    let p = projet(&db).await;

    vue::declarer(&db, &vue("visualisation", "carte-graphe", 3, 1)).await.unwrap();
    let mut propre = vue("tableau", "tableau-dense", 1, 3);
    propre.projet_id = Some(p);
    vue::declarer(&db, &propre).await.unwrap();

    assert_eq!(
        vue::pour_sujet(&db, p, "stack").await.unwrap().len(),
        2,
        "deux genres différents coexistent — c'est le coût qui les départagera"
    );
}

/// La capacité requise **écarte** une vue du choix, elle ne la masque pas.
///
/// Le masquage a été aboli par l'idéation : ce qui n'est pas rendable ici sera
/// remplacé par un cran plus bas de l'échelle de dégradation, pas par du vide.
/// Ici on prouve seulement le filtre ; la dégradation viendra.
#[tokio::test]
async fn la_capacite_requise_ecarte_sans_masquer() {
    let db = base().await;
    sujet_stack(&db).await;
    let p = projet(&db).await;

    let mut riche = vue("visualisation", "carte-graphe", 3, 1);
    riche.capacite_requise = Some("graphe-interactif".into());
    vue::declarer(&db, &riche).await.unwrap();
    vue::declarer(&db, &vue("mention", "badge", 0, 0)).await.unwrap();

    let vues = vue::pour_sujet(&db, p, "stack").await.unwrap();
    assert_eq!(vues.len(), 2, "la table les porte toutes les deux");

    let pauvre: Vec<&solo_core::vue::Vue> =
        vues.iter().filter(|v| v.rendable_par(&[])).collect();
    assert_eq!(pauvre.len(), 1);
    assert_eq!(pauvre[0].cible, "badge");

    let capable: Vec<&solo_core::vue::Vue> = vues
        .iter()
        .filter(|v| v.rendable_par(&["graphe-interactif".to_string()]))
        .collect();
    assert_eq!(capable.len(), 2);
}

/// Redéclarer corrige les coûts sans dupliquer la ligne.
///
/// « Deux lignes identiques aux coûts différents seraient deux avis sans
/// arbitre » — c'est la contrainte de `fournisseur`, portée d'une colonne de
/// plus pour tenir compte de la portée.
#[tokio::test]
async fn redeclarer_corrige_les_couts() {
    let db = base().await;
    sujet_stack(&db).await;
    let p = projet(&db).await;

    vue::declarer(&db, &vue("visualisation", "carte-graphe", 3, 1)).await.unwrap();
    let corrigee = vue::declarer(&db, &vue("visualisation", "carte-graphe", 2, 1))
        .await
        .unwrap();

    assert_eq!(vue::pour_sujet(&db, p, "stack").await.unwrap().len(), 1);
    assert_eq!(corrigee.cout_rendu, 2);
}

/// **Test structurel** — la cible reste opaque au cœur.
///
/// Le module ne doit contenir aucune interprétation d'un nom de composant : ni
/// `match cible`, ni liste de cibles connues. C'est ce qui rend le client
/// remplaçable, donc ce qui permet à la même interface de tourner dans la
/// fenêtre et dans un navigateur.
#[test]
fn la_cible_n_est_jamais_interpretee() {
    let source = include_str!("../src/vue.rs");
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    for interprete in ["match cible", "cible ==", "cible.starts_with", "cible.contains"] {
        assert!(
            !code.contains(interprete),
            "`{interprete}` : le cœur lirait le nom d'un composant, et le client \
             cesserait d'être remplaçable"
        );
    }
}

/// Désactiver plutôt que supprimer : un usage compté s'y rattachera.
#[tokio::test]
async fn desactiver_conserve_la_ligne() {
    let db = base().await;
    sujet_stack(&db).await;
    let p = projet(&db).await;

    let v = vue::declarer(&db, &vue("tableau", "tableau-dense", 1, 3)).await.unwrap();
    vue::desactiver(&db, &v.uid).await.unwrap();

    assert!(vue::pour_sujet(&db, p, "stack").await.unwrap().is_empty());
    assert_eq!(
        vue::toutes(&db, "stack").await.unwrap().len(),
        1,
        "la ligne reste : un compte d'usage orphelin serait pire qu'une ligne inactive"
    );
}
