//! Proposer avec sa portée, et garder la décision — tâches
//! `intra-proposition-portee` et `intra-decision-conservee`.
//!
//! « Présenter le changement d'organisation comme une **proposition**,
//! accompagnée de sa **portée** : ce projet seulement, ou tout le groupe.
//! L'utilisateur tranche, et c'est **la seule chose qui modifie le contexte
//! global**. »
//!
//! ## Qui constate, qui décide
//!
//! Le motif (S73) constate et autorise. Ce module **propose**, par le canal des
//! demandes — donc soumis au budget d'interruptions (S40), reportable (S21), au
//! format `choix` (S52). La personne décide. Le système ne réorganise jamais de
//! lui-même : c'est la vague 3 du thème Évolution, et c'est tout son principe.
//!
//! ## La portée n'est pas un détail de formulaire
//!
//! > « Sans portée déclarée, un réglage pris dans un projet contamine le groupe
//! > ou reste inutilement local, et personne ne sait lequel des deux s'est
//! > produit. La portée est ce qui distingue une préférence d'une
//! > réorganisation. »
//!
//! ## Un refus n'est jamais reposé à l'identique
//!
//! C'est un défaut déjà rencontré et corrigé une fois dans ce dépôt, sur les
//! sollicitations (S21). L'empreinte `(genre du motif, cible)` porte le refus ;
//! la même observation produit le même motif, qui ne produit **plus** de
//! proposition. Sinon une bonne idée devient du harcèlement.
//!
//! ## Garder la décision sert aussi à la défaire
//!
//! `applique` dit en toutes lettres ce qui a été fait. Sans trace, revenir en
//! arrière est impossible — « et une réorganisation irréversible est une
//! réorganisation qu'on n'ose pas accepter ».

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::contexte_global;
use crate::contexte_local;
use crate::db::Db;
use crate::error::AppResult;
use crate::groupe;
use crate::motif::{Genre, Motif, Portee};
use crate::sollicitation::{self, NouvelleSollicitation};

/// Le concept sous lequel la décision est rangée. Déclaré au socle (S23).
pub const CONCEPT: &str = "organisation-retenue";

pub const PROPOSEE: &str = "proposee";
pub const ACCEPTEE: &str = "acceptee";
pub const REFUSEE: &str = "refusee";

/// Les trois réponses possibles. Le vocabulaire de la question `choix`.
pub const REPONSE_PROJET: &str = "ce projet";
pub const REPONSE_GROUPE: &str = "tout le groupe";
pub const REPONSE_NON: &str = "non";

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Proposition {
    pub id: i64,
    pub uid: String,
    pub projet_id: i64,
    pub genre_motif: String,
    pub cible: String,
    pub constat: String,
    pub autorise: String,
    pub portee_proposee: String,
    pub sollicitation_id: Option<i64>,
    pub statut: String,
    pub portee_decidee: Option<String>,
    pub decide_le: Option<String>,
    pub applique: String,
}

const CHAMPS: &str = "id, uid, projet_id, genre_motif, cible, constat, autorise, \
     portee_proposee, sollicitation_id, statut, portee_decidee, decide_le, applique";

fn code_genre(g: Genre) -> &'static str {
    match g {
        Genre::ModuleEnTete => "module-en-tete",
        Genre::PageJamaisConsultee => "page-jamais-consultee",
        Genre::ComposantToujoursReplie => "composant-toujours-replie",
    }
}

fn code_portee(p: Portee) -> &'static str {
    match p {
        Portee::Projet => "projet",
        Portee::Groupe => "groupe",
    }
}

/// **Propose** un changement autorisé par un motif. Rend `Some` seulement si
/// une proposition vient d'être **créée** ; `None` si rien n'est à proposer —
/// déjà refusé à l'identique, ou une autre déjà en attente.
///
/// La proposition passe par le canal des demandes, donc par le budget de S40 :
/// six par heure, tous projets confondus. Elle est **reportable** et ne double
/// personne — son rang est celui de n'importe quelle autre demande.
pub async fn proposer(db: &Db, projet_id: i64, motif: &Motif) -> AppResult<Option<Proposition>> {
    let genre = code_genre(motif.genre);

    // **Une à la fois.** Une proposition d'organisation par session consomme
    // déjà la moitié du budget d'interruptions ; en ouvrir plusieurs d'un coup
    // en consommerait tout, pour une seule question au fond — « voulez-vous
    // réorganiser ? ». La suivante attendra que celle-ci soit tranchée.
    let ouverte = sqlx::query_as::<_, Proposition>(&format!(
        "SELECT {CHAMPS} FROM proposition_organisation \n         WHERE projet_id = ? AND statut = 'proposee' ORDER BY id LIMIT 1"
    ))
    .bind(projet_id)
    .fetch_optional(db)
    .await?;
    if ouverte.is_some() {
        return Ok(None);
    }

    // **Jamais à l'identique.** Un refus porte l'empreinte, et il vaut jusqu'à
    // ce que quelqu'un le rouvre — ce n'est pas une durée de silence.
    let existante = sqlx::query_as::<_, Proposition>(&format!(
        "SELECT {CHAMPS} FROM proposition_organisation \
         WHERE projet_id = ? AND genre_motif = ? AND cible = ? \
           AND statut IN ('proposee', 'refusee') \
         ORDER BY id DESC LIMIT 1"
    ))
    .bind(projet_id)
    .bind(genre)
    .bind(&motif.cible)
    .fetch_optional(db)
    .await?;
    if existante.is_some() {
        return Ok(None);
    }

    let libelle = format!(
        "{} — {}. Pour ce projet, ou pour tout le groupe ?",
        motif.constat, motif.autorise
    );
    let demande = sollicitation::poser(
        db,
        projet_id,
        &NouvelleSollicitation {
            concept: CONCEPT.into(),
            libelle: Some(libelle),
            // Une question, pas une proposition pré-remplie : le motif autorise,
            // il ne recommande pas.
            proposee: None,
            recette: None,
            groupe: None,
            reportable: true,
            // Se défait : `applique` garde de quoi revenir en arrière.
            reversible: true,
            format: "choix".into(),
            options: format!("{REPONSE_PROJET}|{REPONSE_GROUPE}|{REPONSE_NON}"),
        },
    )
    .await?;

    sqlx::query(
        "INSERT INTO proposition_organisation \
         (uid, projet_id, genre_motif, cible, constat, autorise, portee_proposee, sollicitation_id) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(projet_id)
    .bind(genre)
    .bind(&motif.cible)
    .bind(&motif.constat)
    .bind(&motif.autorise)
    .bind(code_portee(motif.portee))
    .bind(demande.id)
    .execute(db)
    .await?;

    let p = sqlx::query_as::<_, Proposition>(&format!(
        "SELECT {CHAMPS} FROM proposition_organisation WHERE sollicitation_id = ?"
    ))
    .bind(demande.id)
    .fetch_one(db)
    .await?;
    Ok(Some(p))
}

/// Propose ce que les motifs d'un projet autorisent — **une seule à la fois**.
/// Rend ce qui est **nouvellement** proposé : zéro ou une.
pub async fn proposer_tout(db: &Db, projet_id: i64) -> AppResult<Vec<Proposition>> {
    for m in crate::motif::du_projet(db, projet_id).await? {
        if let Some(p) = proposer(db, projet_id, &m).await? {
            return Ok(vec![p]);
        }
    }
    Ok(Vec::new())
}

/// **La personne tranche.** Trois réponses : ce projet, tout le groupe, non.
///
/// Oui comme non est conservé, avec la date et le motif. Un « non » ne
/// repropose plus la même empreinte. Un « oui » applique — et c'est le **seul
/// geste** de tout le dépôt autorisé à modifier le contexte global une fois
/// posé.
pub async fn decider(db: &Db, proposition_id: i64, reponse: &str) -> AppResult<Proposition> {
    let p = obtenir(db, proposition_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("proposition inconnue : {proposition_id}"))?;
    if p.statut != PROPOSEE {
        return Err(anyhow::anyhow!(
            "cette proposition est déjà « {} » : décider deux fois écraserait une décision",
            p.statut
        )
        .into());
    }

    let reponse = reponse.trim();
    let portee = match reponse {
        REPONSE_PROJET => Some(Portee::Projet),
        REPONSE_GROUPE => Some(Portee::Groupe),
        REPONSE_NON => None,
        autre => {
            return Err(anyhow::anyhow!(
                "réponse « {autre} » inconnue : {REPONSE_PROJET}, {REPONSE_GROUPE} ou {REPONSE_NON}"
            )
            .into())
        }
    };

    // La demande est répondue d'abord : si l'application échoue, la question
    // reste tranchée et la trace dit ce qui n'a pas pu être fait.
    if let Some(sid) = p.sollicitation_id {
        sollicitation::repondre(db, sid, reponse).await?;
    }

    let (statut, applique) = match portee {
        None => (REFUSEE, String::from("rien — refusé, et ne sera pas reproposé à l'identique")),
        Some(portee) => (ACCEPTEE, appliquer(db, &p, portee).await?),
    };

    sqlx::query(
        "UPDATE proposition_organisation SET statut = ?, portee_decidee = ?, \
         decide_le = strftime('%Y-%m-%dT%H:%M:%fZ','now'), applique = ? WHERE id = ?",
    )
    .bind(statut)
    .bind(portee.map(code_portee))
    .bind(&applique)
    .bind(proposition_id)
    .execute(db)
    .await?;

    Ok(obtenir(db, proposition_id).await?.expect("vient d'être mise à jour"))
}

/// Applique une proposition acceptée, à la portée décidée. Rend ce qui a été
/// fait, en toutes lettres.
///
/// Toute application **oublie les résolutions gardées** : c'est le seul geste
/// qui change ce que le global décide (`intra-resolution-gardee`).
async fn appliquer(db: &Db, p: &Proposition, portee: Portee) -> AppResult<String> {
    let fait = match (p.genre_motif.as_str(), portee) {
        ("module-en-tete", Portee::Groupe) => {
            let g = groupe::du_projet(db, p.projet_id)
                .await?
                .map(|g| g.code)
                .unwrap_or_else(|| crate::socle_presentation::GROUPE.to_string());
            let ancien = contexte_global::organisation(db, &g).await?;
            let tete = ancien.first().map(|m| m.ordre).unwrap_or(0);
            contexte_global::organiser(db, &g, &p.cible, tete - 1, &p.constat).await?;
            format!("« {} » placé en tête du groupe « {g} » (ordre {})", p.cible, tete - 1)
        }
        ("module-en-tete", Portee::Projet) => {
            return Err(anyhow::anyhow!(
                "l'ordre des modules est décidé par le groupe, pas par un projet : \
                 choisissez « {REPONSE_GROUPE} », ou déclarez un groupe pour ce projet"
            )
            .into());
        }
        ("page-jamais-consultee", Portee::Projet) => {
            let (module, page) = p.cible.split_once('/').unwrap_or((&p.cible, ""));
            contexte_local::retirer_page(db, p.projet_id, module, page).await?;
            format!("page « {} » retirée pour ce projet", p.cible)
        }
        ("page-jamais-consultee", Portee::Groupe) => {
            let (module, page) = p.cible.split_once('/').unwrap_or((&p.cible, ""));
            sqlx::query(
                "UPDATE page_declaree SET actif = 0 WHERE module_code = ? AND code = ? \
                 AND projet_id IS NULL",
            )
            .bind(module)
            .bind(page)
            .execute(db)
            .await?;
            format!("page « {} » retirée du socle", p.cible)
        }
        ("composant-toujours-replie", Portee::Projet) => {
            let places: Vec<(String, String)> = sqlx::query_as(
                "SELECT module_code, page_code FROM page_composant \
                 WHERE sujet_code = ? AND actif = 1 AND (projet_id IS NULL OR projet_id = ?)",
            )
            .bind(&p.cible)
            .bind(p.projet_id)
            .fetch_all(db)
            .await?;
            for (m, pg) in &places {
                contexte_local::retirer_composant(db, p.projet_id, m, pg, &p.cible).await?;
            }
            format!("« {} » retiré de {} page(s) pour ce projet", p.cible, places.len())
        }
        ("composant-toujours-replie", Portee::Groupe) => {
            sqlx::query(
                "UPDATE page_composant SET actif = 0 WHERE sujet_code = ? AND projet_id IS NULL",
            )
            .bind(&p.cible)
            .execute(db)
            .await?;
            format!("« {} » retiré des pages du socle", p.cible)
        }
        (genre, _) => {
            return Err(anyhow::anyhow!("genre de motif inconnu : « {genre} »").into());
        }
    };

    crate::resolution::oublier_tout(db).await?;
    Ok(fait)
}

pub async fn obtenir(db: &Db, id: i64) -> AppResult<Option<Proposition>> {
    Ok(sqlx::query_as::<_, Proposition>(&format!(
        "SELECT {CHAMPS} FROM proposition_organisation WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// Toutes les propositions d'un projet — décidées comprises. C'est
/// l'historique qui permet de défaire.
pub async fn historique(db: &Db, projet_id: i64) -> AppResult<Vec<Proposition>> {
    Ok(sqlx::query_as::<_, Proposition>(&format!(
        "SELECT {CHAMPS} FROM proposition_organisation WHERE projet_id = ? ORDER BY id DESC"
    ))
    .bind(projet_id)
    .fetch_all(db)
    .await?)
}

/// Rouvre un refus : geste explicite, jamais automatique — comme pour une
/// sollicitation refusée (S21).
pub async fn rouvrir(db: &Db, proposition_id: i64) -> AppResult<()> {
    sqlx::query(
        "DELETE FROM proposition_organisation WHERE id = ? AND statut = 'refusee'",
    )
    .bind(proposition_id)
    .execute(db)
    .await?;
    Ok(())
}
