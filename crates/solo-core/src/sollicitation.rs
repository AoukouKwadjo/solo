//! Questions et propositions — tâche d'idéation `archi-questions`.
//!
//! « Afficher les questions et les propositions, recueillir les réponses et les
//! ranger. La réponse redevient une **source d'entrée ordinaire**, donc du
//! contexte pour la fois suivante. C'est la seule capacité qui ne se dégrade sur
//! aucun support. »
//!
//! ## La voie de secours universelle
//!
//! Demander marche partout : fenêtre, navigateur, téléphone. Lancer une commande
//! n'existe que sur une machine (cf. `archi-registre-verbes`, où le verbe
//! `question` serait le seul sans capacité requise). C'est ce qui fait de la
//! question la sortie de secours du circuit des fournisseurs — celle qui reste
//! quand tout le reste est indisponible.
//!
//! ## Une question posée doit survivre à la fermeture de l'app
//!
//! Sinon elle sera reposée, et c'est le comportement le plus sûr pour épuiser
//! quelqu'un. D'où une table, un statut, et **au plus une question ouverte par
//! (projet, concept)** — garanti par un index partiel, pas par la discipline du
//! code appelant.
//!
//! ## Répondre, c'est ranger
//!
//! Une réponse n'est pas un message : elle est **écrite en mémoire** sous le
//! concept demandé, avec l'origine `question`. Elle devient donc, dès la fois
//! suivante, un ingrédient présent comme un autre — indiscernable d'une valeur
//! calculée ou lue. C'est tout ce que veut dire « source d'entrée ordinaire ».

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;
use crate::fournisseur::Plan;

/// Origine notée en mémoire quand une réponse arrive.
pub const ORIGINE: &str = "question";

/// Une demande faite à un humain.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Sollicitation {
    pub id: i64,
    pub uid: String,
    pub projet_id: i64,
    pub concept: String,
    pub libelle: String,
    /// `question` (on ne sait pas) ou `proposition` (on croit savoir).
    pub genre: String,
    /// Valeur pré-remplie d'une proposition.
    pub proposee: Option<String>,
    pub statut: String,
    pub reponse: Option<String>,
    pub recette: Option<String>,
    /// Demandes nées du même passage et regroupables : même code de groupe.
    /// C'est ce qui fait « une demande » là où il y avait trois manques
    /// (`archi-champs-sollicitation`).
    pub groupe: Option<String>,
    /// « Pas maintenant » est-il acceptable pour celle-ci ?
    pub reportable: i64,
    /// Ce qui suivra est-il défaisable ? Le réversible se propose, le définitif
    /// se confirme.
    pub reversible: i64,
    /// Le format attendu de la réponse (`archi-reponse-fichiers`, S52).
    pub format: String,
    /// Les options d'un format `choix`, séparées par des `|`.
    pub options: String,
    pub cree_le: String,
}

// ── Le vocabulaire des formats de réponse (`archi-reponse-fichiers`) ────────
//
// « Ajouter « **fichiers** » au vocabulaire des formats de réponse, aux côtés de
// choix, texte et échelle. Une question peut alors demander des maquettes ou des
// documents, et **l'envoi emprunte le canal du dialogue déjà existant**. »
//
// Le vocabulaire est **fermé, dans le code** — comme les verbes (S18) et les
// classes d'opération (S34), et pour une raison propre : chaque format suppose
// une **manière de valider la réponse**. En ajouter un par une ligne en base
// donnerait un format que personne ne sait vérifier, donc une question dont la
// réponse n'est contrôlée par rien.

/// Un format de réponse, et ce qu'il exige.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Format {
    pub code: &'static str,
    pub description: &'static str,
    /// Ce format attend-il des **fichiers confiés** (S50) plutôt qu'une valeur ?
    pub attend_fichiers: bool,
}

/// **Les cinq formats.** `texte` reste le défaut : les demandes écrites avant
/// S52 ne changent pas de comportement.
pub const FORMATS: &[Format] = &[
    Format {
        code: "texte",
        description: "Une valeur libre. Le défaut, et le seul format d'avant S52.",
        attend_fichiers: false,
    },
    Format {
        code: "choix",
        description: "Une des options déclarées, et rien d'autre.",
        attend_fichiers: false,
    },
    Format {
        code: "echelle",
        description: "Un entier de 0 à 10.",
        attend_fichiers: false,
    },
    Format {
        code: "booleen",
        description: "oui ou non.",
        attend_fichiers: false,
    },
    Format {
        code: "fichiers",
        description: "Un ou plusieurs fichiers déjà confiés au projet (S50), \
                      nommés par leur emplacement.",
        attend_fichiers: true,
    },
];

/// Borne de l'échelle. Constante déclarée : une échelle dont les bornes bougent
/// n'est plus une échelle.
pub const ECHELLE_MAX: i64 = 10;

/// Le format portant ce code.
pub fn format(code: &str) -> Option<&'static Format> {
    FORMATS.iter().find(|f| f.code == code.trim())
}

/// **Le refus.** Un format inconnu n'entre pas : une question dont la réponse
/// n'est contrôlée par rien vaut moins qu'une question qu'on n'a pas posée.
pub fn exiger_format(code: &str) -> AppResult<&'static Format> {
    format(code).ok_or_else(|| {
        anyhow::anyhow!(
            "format de réponse inconnu : « {} ». Les formats sont {} — ils ne s'étendent \
             pas par une ligne en base, parce que chacun suppose une manière de vérifier \
             la réponse.",
            code.trim(),
            FORMATS.iter().map(|f| f.code).collect::<Vec<_>>().join(", ")
        )
        .into()
    })
}

/// **Vérifie une réponse contre son format.** Fonction pure : ni base, ni
/// horloge — le contrôle d'un `choix` ou d'une `echelle` ne demande rien d'autre
/// que la déclaration et la réponse.
///
/// Le format `fichiers` n'est **pas** vérifiable ici : il faut savoir ce qui a
/// été confié au projet. `repondre` s'en charge.
pub fn valider(format: &str, options: &str, reponse: &str) -> AppResult<()> {
    let f = exiger_format(format)?;
    let reponse = reponse.trim();
    if reponse.is_empty() {
        return Err(anyhow::anyhow!(
            "réponse vide : une absence se déclare en refusant, pas en écrivant du vide."
        )
        .into());
    }
    match f.code {
        "choix" => {
            let permises: Vec<&str> = options.split('|').map(str::trim).filter(|o| !o.is_empty()).collect();
            if permises.is_empty() {
                return Err(anyhow::anyhow!(
                    "un choix sans options déclarées ne se répond pas : la question ne dit \
                     pas entre quoi choisir."
                )
                .into());
            }
            if !permises.contains(&reponse) {
                return Err(anyhow::anyhow!(
                    "« {reponse} » n'est pas une des options déclarées ({}). Une réponse hors \
                     liste serait rangée en mémoire comme si elle valait les autres.",
                    permises.join(", ")
                )
                .into());
            }
        }
        "echelle" => {
            let n: i64 = reponse.parse().map_err(|_| {
                anyhow::anyhow!(
                    "« {reponse} » n'est pas un nombre. Une échelle relue comme du texte \
                     accepterait « à peu près sept »."
                )
            })?;
            if !(0..=ECHELLE_MAX).contains(&n) {
                return Err(anyhow::anyhow!(
                    "« {n} » est hors de l'échelle (0 à {ECHELLE_MAX})."
                )
                .into());
            }
        }
        "booleen" => {
            if !matches!(reponse.to_lowercase().as_str(), "oui" | "non") {
                return Err(anyhow::anyhow!(
                    "« {reponse} » n'est ni « oui » ni « non »."
                )
                .into());
            }
        }
        _ => {}
    }
    Ok(())
}

/// Ce qu'il faut pour poser une demande.
#[derive(Debug, Clone, Deserialize)]
pub struct NouvelleSollicitation {
    pub concept: String,
    #[serde(default)]
    pub libelle: Option<String>,
    #[serde(default)]
    pub proposee: Option<String>,
    #[serde(default)]
    pub recette: Option<String>,
    #[serde(default)]
    pub groupe: Option<String>,
    #[serde(default = "vrai")]
    pub reportable: bool,
    #[serde(default)]
    pub reversible: bool,
    /// Le format attendu (`archi-reponse-fichiers`). Absent = `texte`.
    #[serde(default = "texte")]
    pub format: String,
    /// Les options d'un `choix`, séparées par des `|`.
    #[serde(default)]
    pub options: String,
}

fn texte() -> String {
    "texte".to_string()
}

fn vrai() -> bool {
    true
}

pub const OUVERTE: &str = "ouverte";
pub const REPONDUE: &str = "repondue";
pub const REFUSEE: &str = "refusee";

/// Formulation par défaut. Volontairement plate : une question inventée par
/// l'outil ne doit pas avoir l'air d'être écrite par quelqu'un qui sait.
fn libelle_par_defaut(concept: &str) -> String {
    format!("Quelle est la valeur de « {concept} » ?")
}

/// Pose une demande, ou renvoie celle qui est **déjà ouverte** pour ce concept.
///
/// Idempotent par construction : préparer deux fois la même recette ne produit
/// pas deux questions. C'est ce qui permet d'appeler [`depuis_plan`] à chaque
/// affichage sans y penser.
pub async fn poser(
    db: &Db,
    projet_id: i64,
    nouvelle: &NouvelleSollicitation,
) -> AppResult<Sollicitation> {
    let concept = nouvelle.concept.trim();
    // Une réponse doit avoir où être rangée : le concept est donc contrôlé,
    // comme partout ailleurs dans la couche décision.
    crate::concept::exiger(db, &[concept]).await?;

    if let Some(ouverte) = ouverte_pour(db, projet_id, concept).await? {
        return Ok(ouverte);
    }

    let genre = if nouvelle.proposee.is_some() {
        "proposition"
    } else {
        "question"
    };
    let libelle = nouvelle
        .libelle
        .as_deref()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| libelle_par_defaut(concept));

    // Le format se vérifie **à la pose**, pas à la réponse : découvrir qu'une
    // question était impossible à répondre au moment où quelqu'un y répond, ce
    // serait avoir dérangé pour rien.
    let format = exiger_format(&nouvelle.format)?;
    if format.code == "choix" && nouvelle.options.trim().is_empty() {
        return Err(anyhow::anyhow!(
            "une question à choix sans options ne dit pas entre quoi choisir. \
             Déclare-les, séparées par « | »."
        )
        .into());
    }

    sqlx::query(
        "INSERT INTO sollicitation (uid, projet_id, concept, libelle, genre, proposee, \
                                    recette, groupe, reportable, reversible, format, options) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(projet_id)
    .bind(concept)
    .bind(&libelle)
    .bind(genre)
    .bind(&nouvelle.proposee)
    .bind(&nouvelle.recette)
    .bind(&nouvelle.groupe)
    .bind(i64::from(nouvelle.reportable))
    .bind(i64::from(nouvelle.reversible))
    .bind(format.code)
    .bind(nouvelle.options.trim())
    .execute(db)
    .await?;

    ouverte_pour(db, projet_id, concept)
        .await?
        .ok_or_else(|| anyhow::anyhow!("sollicitation introuvable après création").into())
}

async fn ouverte_pour(
    db: &Db,
    projet_id: i64,
    concept: &str,
) -> AppResult<Option<Sollicitation>> {
    let ligne = sqlx::query_as::<_, Sollicitation>(
        "SELECT id, uid, projet_id, concept, libelle, genre, proposee, statut, reponse, \
                recette, groupe, reportable, reversible, format, options, cree_le \
         FROM sollicitation WHERE projet_id = ? AND concept = ? AND statut = 'ouverte'",
    )
    .bind(projet_id)
    .bind(concept)
    .fetch_optional(db)
    .await?;
    Ok(ligne)
}

/// Transforme un plan en demandes : une par ingrédient manquant **dont une voie
/// déclarée est une question**.
///
/// Rien n'est demandé pour un ingrédient qu'un calcul ou le magasin pourrait
/// livrer : déranger quelqu'un pour ce que la machine sait faire est exactement
/// ce que l'arbitrage existe pour éviter. Et rien n'est demandé pour une impasse
/// — personne n'a déclaré que quelqu'un savait répondre.
/// Les quatre drapeaux s'appliquent ici (`archi-champs-sollicitation`) :
///
/// - **moment opportun** : une voie qui ne se demande qu'au repos est ignorée
///   pendant une exécution, et réciproquement ;
/// - **regroupable** : les demandes regroupables d'un même passage partagent un
///   code de groupe — trois manques, **une** demande ;
/// - **reportable** et **réversible** : portés tels quels sur la demande, pour
///   que celui qui l'affiche sache s'il peut proposer « pas maintenant » et s'il
///   propose ou fait confirmer ;
/// - **les refus sont conservés** : un concept déjà refusé n'est pas redemandé.
///   Sans cela, le prochain affichage reposerait la question, et « pas
///   maintenant » n'aurait servi à rien.
pub async fn depuis_plan(db: &Db, projet_id: i64, plan: &Plan) -> AppResult<Vec<Sollicitation>> {
    // Un seul code pour tout ce qui est regroupable dans ce passage.
    let groupe = crate::identite::nouvel_uid();
    let mut posees = Vec::new();

    for piste in &plan.pistes {
        if piste.connu {
            continue;
        }
        // La **première** voie, donc la moins coûteuse au moment considéré : si
        // ce n'est pas une question, on n'a rien à demander.
        let Some(premiere) = piste.voies.first() else {
            continue;
        };
        if premiere.genre != "question" {
            continue;
        }
        // Moment opportun : déclaré et différent du moment courant → on se tait.
        if let Some(opportun) = premiere
            .moment_opportun
            .as_deref()
            .and_then(crate::fournisseur::Moment::depuis_code)
        {
            if opportun != plan.moment {
                continue;
            }
        }
        if a_ete_refuse(db, projet_id, &piste.concept).await? {
            continue;
        }

        posees.push(
            poser(
                db,
                projet_id,
                &NouvelleSollicitation {
                    concept: piste.concept.clone(),
                    // La `cible` d'une voie « question » porte sa formulation.
                    libelle: premiere.cible.clone(),
                    proposee: None,
                    recette: Some(plan.recette.clone()),
                    // Non regroupable → son propre groupe, donc seule.
                    groupe: Some(if premiere.regroupable != 0 {
                        groupe.clone()
                    } else {
                        crate::identite::nouvel_uid()
                    }),
                    reportable: premiere.reportable != 0,
                    reversible: premiere.reversible != 0,
                    // Une voie ne déclare pas encore de format attendu : elle
                    // demande une valeur, et une valeur est du texte.
                    format: texte(),
                    options: String::new(),
                },
            )
            .await?,
        );
    }
    Ok(posees)
}

/// Ce concept a-t-il déjà été refusé pour ce projet ?
///
/// C'est la moitié « conserver les refus » de la tâche : un refus n'est pas un
/// échec qu'on réessaie, c'est une réponse — *pas maintenant* — et la respecter
/// est ce qui rend le mot crédible.
async fn a_ete_refuse(db: &Db, projet_id: i64, concept: &str) -> AppResult<bool> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sollicitation \
         WHERE projet_id = ? AND concept = ? AND statut = 'refusee'",
    )
    .bind(projet_id)
    .bind(concept)
    .fetch_one(db)
    .await?;
    Ok(n > 0)
}

/// Les demandes d'un projet, les plus récentes d'abord. `statut = None` = toutes.
pub async fn lister(
    db: &Db,
    projet_id: i64,
    statut: Option<&str>,
) -> AppResult<Vec<Sollicitation>> {
    let sql = "SELECT id, uid, projet_id, concept, libelle, genre, proposee, statut, reponse, \
                      recette, groupe, reportable, reversible, format, options, cree_le \
               FROM sollicitation WHERE projet_id = ? AND (? IS NULL OR statut = ?) \
               ORDER BY cree_le DESC, id DESC";
    let lignes = sqlx::query_as::<_, Sollicitation>(sql)
        .bind(projet_id)
        .bind(statut)
        .bind(statut)
        .fetch_all(db)
        .await?;
    Ok(lignes)
}

/// **Répondre, c'est ranger.** La réponse est écrite en mémoire sous le concept
/// demandé, puis la demande est close.
///
/// L'ordre compte : si l'écriture en mémoire échoue (concept retiré entre-temps,
/// valeur vide), la demande reste **ouverte**. Une question close sans réponse
/// rangée serait une information perdue et une question qu'on ne reposera pas.
pub async fn repondre(db: &Db, id: i64, reponse: &str) -> AppResult<Sollicitation> {
    let demande = obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("sollicitation inconnue : {id}"))?;
    if demande.statut != OUVERTE {
        return Err(anyhow::anyhow!(
            "cette demande est déjà « {} » : répondre deux fois écraserait une décision.",
            demande.statut
        )
        .into());
    }

    // Le format contraint la réponse (S52) : sans ça, une échelle accepterait
    // « à peu près sept » et un choix accepterait une option qui n'existe pas.
    valider(&demande.format, &demande.options, reponse)?;
    if exiger_format(&demande.format)?.attend_fichiers {
        exiger_fichiers_confies(db, demande.projet_id, reponse).await?;
    }

    crate::memoire::noter(db, demande.projet_id, &demande.concept, reponse, ORIGINE).await?;

    sqlx::query(
        "UPDATE sollicitation SET statut = 'repondue', reponse = ?, \
         maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?",
    )
    .bind(reponse)
    .bind(id)
    .execute(db)
    .await?;

    obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("sollicitation introuvable après réponse").into())
}

/// **Une réponse « fichiers » nomme ce qui a déjà atterri.**
///
/// « L'envoi emprunte le canal du dialogue déjà existant » : le fichier est
/// confié par la voie de S50, puis la réponse le **nomme**. Elle ne transporte
/// donc aucun octet — c'est la règle « par référence » appliquée au dialogue.
///
/// Un emplacement qui ne correspond à rien est refusé : une réponse qui nomme un
/// fichier jamais arrivé serait rangée en mémoire comme si elle valait les
/// autres, et la question ne serait plus jamais reposée.
async fn exiger_fichiers_confies(db: &Db, projet_id: i64, reponse: &str) -> AppResult<()> {
    let mut inconnus = Vec::new();
    for nomme in reponse.split('|').map(str::trim).filter(|c| !c.is_empty()) {
        // On accepte le nom seul ou l'emplacement complet : la personne répond,
        // elle ne récite pas un chemin.
        let chemin = if nomme.starts_with(crate::asset::DOSSIER) {
            nomme.to_string()
        } else {
            crate::asset::emplacement(nomme)
        };
        if crate::asset::obtenir(db, projet_id, &chemin).await?.is_none() {
            inconnus.push(nomme.to_string());
        }
    }
    if !inconnus.is_empty() {
        return Err(anyhow::anyhow!(
            "ces fichiers n'ont pas été confiés à ce projet : {}. Un fichier s'envoie \
             d'abord (il atterrit dans « {} »), la réponse le nomme ensuite — elle ne \
             transporte jamais les octets.",
            inconnus.join(", "),
            crate::asset::DOSSIER
        )
        .into());
    }
    Ok(())
}

/// « Pas maintenant. » La demande est close **sans** valeur, et conservée.
///
/// Conserver le refus est le début de `archi-champs-sollicitation` : la question
/// ne réapparaît pas au prochain affichage (l'index partiel ne porte que sur les
/// ouvertes, mais rien ne la rouvre tant que personne ne le demande).
pub async fn refuser(db: &Db, id: i64) -> AppResult<Sollicitation> {
    let demande = obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("sollicitation inconnue : {id}"))?;
    // Un drapeau qui ne contraint rien serait décoratif : une demande déclarée
    // non reportable ne peut pas être remise à plus tard.
    if demande.reportable == 0 {
        return Err(anyhow::anyhow!(
            "« {} » n'est pas reportable : la voie qui l'a demandée déclare que \
             la suite ne peut pas attendre. Réponds, ou retire l'exigence.",
            demande.concept
        )
        .into());
    }

    sqlx::query(
        "UPDATE sollicitation SET statut = 'refusee', \
         maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE id = ? AND statut = 'ouverte'",
    )
    .bind(id)
    .execute(db)
    .await?;
    obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("sollicitation inconnue : {id}").into())
}

/// Rouvre une demande refusée — **acte délibéré**.
///
/// Conserver un refus ne doit pas être une condamnation : « pas maintenant »
/// veut dire *pas maintenant*. Ce qui compte est que la réouverture vienne de
/// quelqu'un, jamais du prochain affichage.
pub async fn rouvrir(db: &Db, id: i64) -> AppResult<Sollicitation> {
    let demande = obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("sollicitation inconnue : {id}"))?;
    if demande.statut == REPONDUE {
        return Err(anyhow::anyhow!(
            "« {} » a déjà une réponse : oublie la valeur en mémoire pour la redemander.",
            demande.concept
        )
        .into());
    }
    if ouverte_pour(db, demande.projet_id, &demande.concept)
        .await?
        .is_some()
    {
        return Err(anyhow::anyhow!(
            "une demande est déjà ouverte pour « {} ».",
            demande.concept
        )
        .into());
    }

    sqlx::query(
        "UPDATE sollicitation SET statut = 'ouverte', \
         maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?",
    )
    .bind(id)
    .execute(db)
    .await?;
    obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("sollicitation introuvable après réouverture").into())
}

/// Les demandes d'un groupe : ce qui doit être présenté **ensemble**.
pub async fn groupe(db: &Db, projet_id: i64, groupe: &str) -> AppResult<Vec<Sollicitation>> {
    let lignes = sqlx::query_as::<_, Sollicitation>(
        "SELECT id, uid, projet_id, concept, libelle, genre, proposee, statut, reponse, \
                recette, groupe, reportable, reversible, format, options, cree_le \
         FROM sollicitation WHERE projet_id = ? AND groupe = ? ORDER BY id",
    )
    .bind(projet_id)
    .bind(groupe)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Une demande par son identifiant.
pub async fn obtenir(db: &Db, id: i64) -> AppResult<Option<Sollicitation>> {
    let ligne = sqlx::query_as::<_, Sollicitation>(
        "SELECT id, uid, projet_id, concept, libelle, genre, proposee, statut, reponse, \
                recette, groupe, reportable, reversible, format, options, cree_le \
         FROM sollicitation WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(ligne)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_formulation_par_defaut_ne_fait_pas_semblant_de_savoir() {
        let l = libelle_par_defaut("port-dev");
        assert!(l.contains("port-dev"));
        assert!(l.ends_with('?'));
    }
}
