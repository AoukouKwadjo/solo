//! Test de session **S66** — idéation `intrafassage`, vague indissociable :
//! `intra-degradation`, `intra-budget-densite`, `intra-place-du-reste` et
//! `intra-preference-explication`.
//!
//! « Livrer le budget de densité sans l'endroit du reste produirait exactement
//! le défaut que l'idéation cherche à supprimer. **Les deux vont ensemble ou pas
//! du tout.** »
//!
//! Le moment décisif : **rien n'a disparu, tout est au moins mentionné**.

use solo_core::db::{self, Db};
use solo_core::densite::{self, Cran, Verdict, DENSITE_PREVIENT, DENSITE_REFUSE};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::sujet::{self, NouveauSujet};
use solo_core::vue::{self, Moment, NouvelleVue};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s66_db_{}_{n}_{}",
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
            nom: "Densite".into(),
            chemin: format!("/tmp/s66p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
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

#[allow(clippy::too_many_arguments)]
async fn v(
    db: &Db,
    sujet_code: &str,
    genre: &str,
    cible: &str,
    rendu: i64,
    attention: i64,
    cran: Option<&str>,
) {
    vue::declarer(
        db,
        &NouvelleVue {
            sujet_code: sujet_code.into(),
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
            cran: cran.map(str::to_string),
        },
    )
    .await
    .unwrap();
}

/* ── intra-degradation ───────────────────────────────────────────────────── */

/// **L'échelle ne descend jamais à zéro.**
///
/// Un sujet sans aucune vue déclarée obtient quand même une mention, fabriquée
/// depuis son libellé. C'est ce qui rend « le système ne cache jamais rien »
/// vérifiable au lieu d'être un principe.
#[tokio::test]
async fn un_sujet_sans_aucune_vue_obtient_quand_meme_une_mention() {
    let db = base().await;
    let p = projet(&db).await;
    suj(&db, "orphelin", "Le sujet orphelin").await;

    let montre = densite::degrader(&db, p, "orphelin", Moment::CoupDOeil, &[], 99)
        .await
        .unwrap();

    assert_eq!(montre.cran, Cran::Mention);
    assert_eq!(montre.libelle, "Le sujet orphelin");
    assert_eq!(montre.charge, 0, "le plancher ne coûte rien");
    assert!(
        montre.parce_que.contains("aucune vue déclarée"),
        "et il dit pourquoi il est descendu : {}",
        montre.parce_que
    );
}

/// Le plafond fait descendre l'échelle, cran par cran.
#[tokio::test]
async fn le_plafond_fait_descendre_l_echelle() {
    let db = base().await;
    let p = projet(&db).await;
    suj(&db, "stack", "Stack").await;
    v(&db, "stack", "visualisation", "carte", 2, 3, Some("plein")).await;
    v(&db, "stack", "valeur", "resume", 0, 1, Some("partiel")).await;

    // Budget large : le plein passe.
    let large = densite::degrader(&db, p, "stack", Moment::CoupDOeil, &[], 99).await.unwrap();
    assert_eq!(large.cran, Cran::Plein);
    assert_eq!(large.charge, 3);

    // Budget étroit : le plein ne tient pas, le partiel oui.
    let etroit = densite::degrader(&db, p, "stack", Moment::CoupDOeil, &[], 1).await.unwrap();
    assert_eq!(etroit.cran, Cran::Partiel);
    assert_eq!(etroit.charge, 1);
    assert!(
        etroit.parce_que.contains("coûte 3 d'attention"),
        "la descente doit être expliquée : {}",
        etroit.parce_que
    );

    // Aucun budget : le plancher, qui tient toujours.
    let nul = densite::degrader(&db, p, "stack", Moment::CoupDOeil, &[], 0).await.unwrap();
    assert_eq!(nul.cran, Cran::Mention);
}

/// Il n'y a **pas de cinquième cran**, et un cran inventé est refusé à
/// l'écriture.
#[tokio::test]
async fn il_n_y_a_pas_de_cinquieme_cran() {
    let db = base().await;
    suj(&db, "stack", "Stack").await;

    let erreur = vue::declarer(
        &db,
        &NouvelleVue {
            sujet_code: "stack".into(),
            genre: "valeur".into(),
            cible: "x".into(),
            cout_rendu: 0,
            cout_attention: 0,
            projet_id: None,
            capacite_requise: None,
            moment_opportun: None,
            condition_opportune: None,
            sujet_opportun: None,
            synthese: false,
            cible_brut: None,
            cran: Some("invisible".into()),
        },
    )
    .await
    .unwrap_err()
    .to_string();

    assert!(erreur.contains("cran d'affichage inconnu"), "{erreur}");
    assert!(
        erreur.contains("pas de cinquième"),
        "le refus doit dire pourquoi le vocabulaire est fermé : {erreur}"
    );
    // Et l'échelle n'a bien que quatre crans, plancher inclus.
    assert_eq!(Cran::tous().len(), 4);
    assert_eq!(Cran::Mention.dessous(), None, "il n'y a pas de cran « rien »");
}

/* ── intra-budget-densite + intra-place-du-reste ─────────────────────────── */

/// **Le moment décisif de la vague** : rien n'a disparu, tout est au moins
/// mentionné.
///
/// Six sujets à 3 d'attention chacun font 18 — bien au-delà du premier seuil
/// (12). Les premiers passent pleins, les suivants descendent, et **aucun n'est
/// retiré**.
#[tokio::test]
async fn rien_ne_disparait_tout_est_au_moins_mentionne() {
    let db = base().await;
    let p = projet(&db).await;
    let sujets: Vec<String> = (0..6).map(|i| format!("s{i}")).collect();
    for code in &sujets {
        suj(&db, code, &format!("Sujet {code}")).await;
        v(&db, code, "visualisation", &format!("v-{code}"), 1, 3, None).await;
    }

    let page = densite::appliquer(&db, p, &sujets, Moment::CoupDOeil, &[])
        .await
        .unwrap();

    let total = page.montres.len() + page.reste.len();
    assert_eq!(total, 6, "les six sujets sont tous quelque part");
    assert!(!page.montres.is_empty(), "les premiers sont servis pleinement");
    assert!(
        !page.reste.is_empty(),
        "et les suivants vont dans l'endroit du reste, pas dans le vide"
    );
    for m in &page.reste {
        assert_eq!(m.cran, Cran::Mention);
        assert!(!m.libelle.is_empty(), "une mention affiche un libellé");
    }
}

/// **Le budget est une règle de mise en avant, pas d'exclusion.**
///
/// L'ordre décide *qui* passe en premier, le budget décide *combien* — exactement
/// le partage du budget de sollicitations (S40).
#[tokio::test]
async fn l_ordre_decide_qui_le_budget_decide_combien() {
    let db = base().await;
    let p = projet(&db).await;
    let sujets: Vec<String> = (0..6).map(|i| format!("s{i}")).collect();
    for code in &sujets {
        suj(&db, code, code).await;
        v(&db, code, "visualisation", &format!("v-{code}"), 1, 3, None).await;
    }

    let page = densite::appliquer(&db, p, &sujets, Moment::CoupDOeil, &[])
        .await
        .unwrap();

    // Ceux qui passent pleins sont les **premiers** de la liste.
    let servis: Vec<&str> = page.montres.iter().map(|m| m.sujet_code.as_str()).collect();
    assert_eq!(
        servis,
        sujets.iter().take(servis.len()).map(String::as_str).collect::<Vec<_>>(),
        "le budget ne réordonne pas : il coupe après"
    );
}

/// La charge se compte en **attention**, pas en composants.
///
/// « Compter les composants ferait qu'une page de dix badges et une page de dix
/// diagrammes pèseraient pareil, ce qui est faux. »
#[tokio::test]
async fn la_charge_se_compte_en_attention_pas_en_composants() {
    let db = base().await;
    let p = projet(&db).await;

    // Dix mentions à 0 : dix composants, charge nulle.
    let legers: Vec<String> = (0..10).map(|i| format!("l{i}")).collect();
    for code in &legers {
        suj(&db, code, code).await;
        v(&db, code, "mention", &format!("b-{code}"), 0, 0, None).await;
    }
    let page_legere = densite::appliquer(&db, p, &legers, Moment::CoupDOeil, &[])
        .await
        .unwrap();
    assert_eq!(page_legere.montres.len(), 10, "dix badges tiennent sans peine");
    assert_eq!(page_legere.charge, 0);
    assert_eq!(page_legere.verdict, Verdict::Passe);

    // Cinq diagrammes à 3 : moitié moins de composants, charge bien plus lourde.
    let lourds: Vec<String> = (0..5).map(|i| format!("d{i}")).collect();
    for code in &lourds {
        suj(&db, code, code).await;
        v(&db, code, "visualisation", &format!("d-{code}"), 1, 3, None).await;
    }
    let page_lourde = densite::appliquer(&db, p, &lourds, Moment::CoupDOeil, &[])
        .await
        .unwrap();
    assert!(
        page_lourde.charge > page_legere.charge,
        "cinq diagrammes doivent peser plus que dix badges"
    );
}

/// Les deux seuils, et leurs deux effets — comme les quotas d'assets (S54).
#[test]
fn deux_seuils_deux_effets() {
    assert_eq!(densite::verdict(0), Verdict::Passe);
    assert_eq!(densite::verdict(DENSITE_PREVIENT), Verdict::Passe);
    assert_eq!(densite::verdict(DENSITE_PREVIENT + 1), Verdict::Previent);
    assert_eq!(densite::verdict(DENSITE_REFUSE), Verdict::Previent);
    assert_eq!(densite::verdict(DENSITE_REFUSE + 1), Verdict::Refuse);
    assert!(
        DENSITE_PREVIENT < DENSITE_REFUSE,
        "prévenir doit venir avant refuser, sinon le premier seuil ne sert à rien"
    );
}

/// **La charge déclarée**, et non la charge après dégradation, est ce que le
/// refus à l'écriture regarde.
///
/// Sinon déclarer trop passerait toujours : la dégradation ramènerait
/// mécaniquement la charge sous le seuil, et le budget ne refuserait jamais rien.
#[tokio::test]
async fn le_refus_regarde_la_charge_declaree_pas_la_charge_degradee() {
    let db = base().await;
    let p = projet(&db).await;
    let sujets: Vec<String> = (0..8).map(|i| format!("s{i}")).collect();
    for code in &sujets {
        suj(&db, code, code).await;
        v(&db, code, "visualisation", &format!("v-{code}"), 1, 3, None).await;
    }

    let declaree = densite::charge_declaree(&db, p, &sujets, Moment::CoupDOeil, &[])
        .await
        .unwrap();
    assert_eq!(declaree, 24, "huit vues à 3 d'attention");
    assert_eq!(densite::verdict(declaree), Verdict::Refuse);

    let apres = densite::appliquer(&db, p, &sujets, Moment::CoupDOeil, &[])
        .await
        .unwrap();
    assert!(
        apres.charge <= DENSITE_PREVIENT,
        "la dégradation ramène toujours la charge sous le seuil — c'est bien pour \
         ça qu'elle ne peut pas servir de garde-fou"
    );
}

/* ── intra-preference-explication ────────────────────────────────────────── */

/// **À coût comparable, la forme qui en dit le plus passe devant.**
///
/// Trois vues de coûts strictement identiques. Sans cette règle, c'est l'ordre
/// alphabétique du genre qui trancherait — c'est-à-dire une décision prise sans
/// le savoir.
#[tokio::test]
async fn a_cout_comparable_l_explication_passe_devant() {
    let db = base().await;
    let p = projet(&db).await;
    suj(&db, "stack", "Stack").await;

    v(&db, "stack", "tableau", "table", 1, 2, None).await;
    v(&db, "stack", "explication", "texte", 1, 2, None).await;
    v(&db, "stack", "valeur", "chiffre", 1, 2, None).await;

    let classees: Vec<String> = vue::classees(&db, p, "stack", Moment::CoupDOeil, &[])
        .await
        .unwrap()
        .into_iter()
        .map(|j| j.vue.cible)
        .collect();

    assert_eq!(
        classees,
        ["texte", "table", "chiffre"],
        "explication > tableau > valeur, à coût égal"
    );
}

/// La préférence **ne supprime aucune vue** : elle départage, et seulement à
/// coût comparable.
///
/// Une explication chère reste derrière un tableau bon marché — sinon la règle
/// deviendrait « préférer l'explication », ce qui n'est pas ce qui est demandé.
#[tokio::test]
async fn la_preference_ne_prime_jamais_sur_le_cout() {
    let db = base().await;
    let p = projet(&db).await;
    suj(&db, "stack", "Stack").await;

    v(&db, "stack", "explication", "long-texte", 1, 3, None).await;
    v(&db, "stack", "tableau", "petite-table", 1, 0, None).await;

    let premiere = vue::meilleure(&db, p, "stack", Moment::CoupDOeil, &[])
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        premiere.cible, "petite-table",
        "la règle vaut à coût comparable, elle ne renverse pas le classement"
    );
}

/* ── Structure ───────────────────────────────────────────────────────────── */

/// **Test structurel** — les seuils sont déclarés, jamais dérivés d'une mesure.
///
/// Discipline de S34 et S39 : un seuil qui suit ce qu'il observe finit par
/// enregistrer l'encombrement du jour au lieu de le refuser.
#[test]
fn les_seuils_sont_declares_jamais_mesures() {
    let source = include_str!("../src/densite.rs");
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    assert!(code.contains("pub const DENSITE_PREVIENT: i64 = 12;"));
    assert!(code.contains("pub const DENSITE_REFUSE: i64 = 20;"));
    for derive in ["moyenne", "AVG(", "percentile", "mediane", "observ"] {
        assert!(
            !code.contains(derive),
            "`{derive}` : un seuil dérivé de la mesure normalise l'encombrement \
             au lieu de le refuser"
        );
    }
}

/// **Test structurel** — la dégradation ne rend jamais « rien ».
///
/// `degrader` rend un `Montre`, pas un `Option<Montre>`. Le type porte la
/// garantie : il n'existe aucune valeur de retour qui signifierait « caché ».
#[test]
fn la_degradation_ne_peut_pas_rendre_rien() {
    let source = include_str!("../src/densite.rs");
    assert!(
        source.contains("plafond: i64,\n) -> AppResult<Montre> {"),
        "degrader doit rendre un Montre, jamais un Option<Montre> : le type est ce \
         qui garantit que l'échelle ne descend pas à zéro"
    );
}

/// **La raison d'une descente doit être la vraie raison.**
///
/// Défaut trouvé en faisant tourner l'agent sur la vraie base : la carte du
/// projet tombait au plancher avec le message « aucune vue au cran plein »,
/// alors que la vraie cause était que le client ne savait pas rendre un graphe.
///
/// Le message **mentait** — et un sujet descendu qui explique mal est pire qu'un
/// sujet descendu, parce qu'on cherche la cause au mauvais endroit.
#[tokio::test]
async fn la_raison_d_une_descente_est_la_vraie_raison() {
    let db = base().await;
    let p = projet(&db).await;
    suj(&db, "carte", "Carte du projet").await;

    // Une seule vue, et elle demande une capacité que le client n'a pas.
    vue::declarer(
        &db,
        &NouvelleVue {
            sujet_code: "carte".into(),
            genre: "visualisation".into(),
            cible: "carte-graphe".into(),
            cout_rendu: 3,
            cout_attention: 1,
            projet_id: None,
            capacite_requise: Some("graphe".into()),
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

    let sans = densite::degrader(&db, p, "carte", Moment::CoupDOeil, &[], 99)
        .await
        .unwrap();
    assert_eq!(sans.cran, Cran::Mention);
    assert!(
        sans.parce_que.contains("ne sait pas rendre"),
        "la raison doit nommer la capacité manquante, pas prétendre qu'aucune vue          n'existe : {}",
        sans.parce_que
    );

    // Avec la capacité, elle passe au plein — et n'a plus rien à expliquer.
    let avec = densite::degrader(
        &db,
        p,
        "carte",
        Moment::CoupDOeil,
        &["graphe".to_string()],
        99,
    )
    .await
    .unwrap();
    assert_eq!(avec.cran, Cran::Plein);
    assert_eq!(avec.parce_que, "", "rien à expliquer quand le plein a tenu");
}

/// Une vue hors de son moment dit **ça**, et pas autre chose.
#[tokio::test]
async fn hors_de_son_moment_se_dit_ainsi() {
    let db = base().await;
    let p = projet(&db).await;
    suj(&db, "detail", "Détail").await;

    vue::declarer(
        &db,
        &NouvelleVue {
            sujet_code: "detail".into(),
            genre: "tableau".into(),
            cible: "table".into(),
            cout_rendu: 0,
            cout_attention: 2,
            projet_id: None,
            capacite_requise: None,
            moment_opportun: Some("examen".into()),
            condition_opportune: None,
            sujet_opportun: None,
            synthese: false,
            cible_brut: None,
            cran: None,
        },
    )
    .await
    .unwrap();

    let montre = densite::degrader(&db, p, "detail", Moment::CoupDOeil, &[], 99)
        .await
        .unwrap();
    assert_eq!(montre.cran, Cran::Mention);
    assert!(
        montre.parce_que.contains("n'a de sens qu'"),
        "{}",
        montre.parce_que
    );
}
