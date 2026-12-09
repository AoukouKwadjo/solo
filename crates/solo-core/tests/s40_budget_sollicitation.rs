//! Test de session **S40** — phase D, tâche `archi-budget-sollicitation`.
//!
//! « Borner le nombre d'interruptions par unité de temps. Au-delà du budget, les
//! sollicitations **ne disparaissent pas** : elles sont triées, les plus urgentes
//! passent, les autres attendent ou rejoignent un endroit consultable à la
//! demande. **Le budget prime sur l'urgence déclarée** d'un déclencheur, sans
//! quoi tout se déclarera urgent. »
//!
//! Deux propriétés portent toute la tâche, et elles se contredisent en
//! apparence : rien ne franchit la borne, et rien n'est perdu. Ce fichier vérifie
//! les deux ensemble — c'est leur conjonction qui fait la valeur du module, une
//! seule des deux donnant soit un outil épuisant, soit un outil qui oublie.
//!
//! Le tri lui-même est prouvé en fonction pure dans `budget.rs` ; ici, on vérifie
//! ce que la base ajoute : la fenêtre, la marque d'émission, et la portée du
//! compteur.

use solo_core::budget;
use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::sollicitation::{self, NouvelleSollicitation};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s40_db_{}_{n}_{}",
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
            chemin: format!("/tmp/s40-{nom}-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

/// Pose `n` demandes distinctes (l'index impose un concept par demande ouverte).
async fn poser_n(db: &Db, projet_id: i64, prefixe: &str, n: usize, groupe: Option<&str>) {
    for i in 0..n {
        let code = format!("{prefixe}-{i}");
        concept::declarer(
            db,
            &NouveauConcept {
                code: code.clone(),
                libelle: None,
                description: None,
                ordre: 0,
            },
        )
        .await
        .unwrap();
        sollicitation::poser(
            db,
            projet_id,
            &NouvelleSollicitation {
                concept: code,
                libelle: None,
                proposee: None,
                recette: None,
                groupe: groupe.map(str::to_string),
                reportable: true,
                reversible: false,
                format: "texte".into(),
                options: String::new(),
            },
        )
        .await
        .unwrap();
    }
}

// ── Les deux propriétés qui portent la tâche ────────────────────────────────

/// **Rien ne franchit la borne, et rien n'est perdu.** Dix demandes, six passent,
/// quatre attendent — et les quatre sont toujours ouvertes, toujours listables.
#[tokio::test]
async fn au_dela_du_budget_les_demandes_attendent_sans_disparaitre() {
    let db = base().await;
    let p = projet(&db, "borne").await;
    poser_n(&db, p, "manque", 10, None).await;

    let r = budget::emettre(&db).await.unwrap();
    assert_eq!(r.passent.len(), budget::PAR_HEURE as usize);
    assert_eq!(r.attendent.len(), 10 - budget::PAR_HEURE as usize);

    // Rien n'a été refusé ni supprimé : les dix sont encore ouvertes.
    let ouvertes = sollicitation::lister(&db, p, Some(sollicitation::OUVERTE))
        .await
        .unwrap();
    assert_eq!(ouvertes.len(), 10, "attendre n'est pas être refusé");

    // Et l'endroit consultable à la demande existe.
    let attente = budget::en_attente(&db, Some(p)).await.unwrap();
    assert_eq!(attente.len(), 4);
    db.close().await;
}

/// Le budget est **global**, pas par projet : la personne interrompue est la
/// même partout. Un budget par projet donnerait, sur quarante projets, quarante
/// fois le budget — c'est-à-dire aucun.
#[tokio::test]
async fn le_budget_est_global_pas_par_projet() {
    let db = base().await;
    let a = projet(&db, "alpha").await;
    let b = projet(&db, "beta").await;

    poser_n(&db, a, "alpha", 4, None).await;
    let premier = budget::emettre(&db).await.unwrap();
    assert_eq!(premier.passent.len(), 4);

    poser_n(&db, b, "beta", 4, None).await;
    let second = budget::emettre(&db).await.unwrap();
    assert_eq!(
        second.passent.len(),
        (budget::PAR_HEURE - 4) as usize,
        "le second projet hérite de ce que le premier a consommé"
    );
    assert_eq!(second.attendent.len(), 2);
    db.close().await;
}

/// Émettre marque : rappeler la fonction ne représente pas deux fois la même
/// demande, et ne la fait pas payer deux fois.
#[tokio::test]
async fn emettre_deux_fois_ne_represente_pas_les_memes_demandes() {
    let db = base().await;
    let p = projet(&db, "idempotent").await;
    poser_n(&db, p, "manque", 3, None).await;

    let premier = budget::emettre(&db).await.unwrap();
    assert_eq!(premier.passent.len(), 3);
    assert_eq!(premier.etat.emises, 3);

    let second = budget::emettre(&db).await.unwrap();
    assert!(second.passent.is_empty(), "elles ont déjà été montrées");
    assert_eq!(second.etat.emises, 3, "et elles n'ont été comptées qu'une fois");
    db.close().await;
}

/// **Poser n'est pas interrompre.** Six demandes créées ne consomment rien tant
/// que rien n'a été présenté — sans quoi préparer une recette viderait le budget
/// avant que personne n'ait rien vu.
#[tokio::test]
async fn poser_ne_consomme_pas_le_budget() {
    let db = base().await;
    let p = projet(&db, "silencieux").await;
    poser_n(&db, p, "manque", 6, None).await;

    let etat = budget::etat(&db).await.unwrap();
    assert_eq!(etat.emises, 0, "rien n'a encore été montré");
    assert_eq!(etat.reste, budget::PAR_HEURE);
    assert_eq!(etat.en_attente, 6);
    db.close().await;
}

/// Un groupe compte pour **une** interruption : sinon le regroupement construit
/// en S21 serait annulé par le compteur de S40.
#[tokio::test]
async fn un_groupe_ne_coute_qu_une_interruption() {
    let db = base().await;
    let p = projet(&db, "groupe").await;
    // Douze demandes en deux groupes de six.
    poser_n(&db, p, "lot-a", 6, Some("g-a")).await;
    poser_n(&db, p, "lot-b", 6, Some("g-b")).await;

    let r = budget::emettre(&db).await.unwrap();
    assert_eq!(r.passent.len(), 12, "les douze lignes passent");
    assert!(r.attendent.is_empty());
    assert_eq!(r.etat.emises, 2, "…parce qu'elles ne font que deux interruptions");
    db.close().await;
}

/// La saturation se lit sans interprétation : `en_attente` qui ne redescend pas
/// est le signal que le budget est trop serré. L'idéation note que « le journal
/// mesure déjà de quoi savoir si le réglage est bon » — encore faut-il que la
/// consommation soit publiée.
#[tokio::test]
async fn l_etat_du_budget_dit_si_le_reglage_tient() {
    let db = base().await;
    let p = projet(&db, "sature").await;
    poser_n(&db, p, "manque", 20, None).await;
    budget::emettre(&db).await.unwrap();

    let etat = budget::etat(&db).await.unwrap();
    assert_eq!(etat.budget, budget::PAR_HEURE);
    assert_eq!(etat.emises, budget::PAR_HEURE);
    assert_eq!(etat.reste, 0);
    assert_eq!(etat.en_attente, 14, "le signal de saturation est un nombre, pas un jugement");
    assert_eq!(etat.fenetre_secondes, budget::FENETRE_SECONDES);
    db.close().await;
}

/// Une demande répondue cesse d'attendre : le budget ne compte que ce qui est
/// encore ouvert.
#[tokio::test]
async fn repondre_libere_la_file_d_attente() {
    let db = base().await;
    let p = projet(&db, "reponse").await;
    poser_n(&db, p, "manque", 8, None).await;
    let r = budget::emettre(&db).await.unwrap();
    assert_eq!(r.attendent.len(), 2);

    let en_attente = budget::en_attente(&db, Some(p)).await.unwrap();
    sollicitation::repondre(&db, en_attente[0].id, "valeur")
        .await
        .unwrap();

    assert_eq!(
        budget::en_attente(&db, Some(p)).await.unwrap().len(),
        1,
        "une demande répondue n'attend plus"
    );
    db.close().await;
}

// ── Ce que le budget ne doit jamais devenir ─────────────────────────────────

/// Le budget est une **constante déclarée** (S34), pas un réglage dérivé de ce
/// que l'outil interrompt déjà — sinon il entérinerait le niveau d'interruption
/// courant, quel qu'il soit, et cesserait de border quoi que ce soit.
#[test]
fn le_budget_ne_se_calcule_pas() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/budget.rs"),
    )
    .unwrap();
    assert!(source.contains("pub const PAR_HEURE: i64 = 6;"));
    let production: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//") && !l.trim_start().starts_with("///"))
        .collect::<Vec<_>>()
        .join("\n");
    for calcul in ["AVG(", "PAR_HEURE +", "PAR_HEURE *", "budget +="] {
        assert!(
            !production.contains(calcul),
            "« {calcul} » ferait bouger la borne : un budget qui s'élargit n'en est pas un"
        );
    }
}

/// La décision est une **fonction pure** : ni base, ni horloge. C'est ce que
/// l'idéation demande (« un compteur et un tri, donc entièrement
/// déterministe »), et c'est aussi ce qui la garde du bon côté de la frontière
/// de S37.
#[test]
fn la_decision_ne_consulte_ni_base_ni_horloge() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/budget.rs"),
    )
    .unwrap();
    let bloc = source
        .split("pub fn repartir")
        .nth(1)
        .expect("la fonction pure doit exister")
        .split("\n}")
        .next()
        .unwrap();
    for interdit in ["db", "await", "now", "rand", "Instant"] {
        assert!(
            !bloc.contains(interdit),
            "le tri ne doit pas dépendre de « {interdit} » : il doit rendre le même \
             résultat deux fois de suite"
        );
    }
}
