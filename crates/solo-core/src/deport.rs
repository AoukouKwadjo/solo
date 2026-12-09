//! La troisième issue : déporter — tâche `archi-action-deportee`.
//!
//! « Corriger la déclaration de capacités, qui n'offre qu'activer ou masquer.
//! Une action que l'appareil courant ne sait pas exécuter est **déposée en file**
//! à destination d'un agent capable, et la personne est prévenue à
//! l'aboutissement. **Le masquage devient l'exception**, réservé à ce qu'aucun
//! agent connu ne peut faire. Reste le coût réel du principe : **savoir quel
//! agent est capable et joignable**, sans quoi le déport ne promet que la mise
//! en attente. »
//!
//! ## Trois issues, et une seule était vraiment implémentée
//!
//! S4 avait nommé les trois — faire ici, déporter, masquer — mais seule la
//! première et la troisième existaient : un verbe dont la capacité manquait
//! **échouait**. C'était masquer, sous un autre nom.
//!
//! | issue | quand |
//! |---|---|
//! | **faire ici** | cet agent en est capable |
//! | **déporter** | un agent connu en est capable |
//! | **masquer** | *aucun agent connu* n'en est capable — et c'est devenu l'exception |
//!
//! ## Le coût réel, écrit plutôt que caché
//!
//! L'idéation le pose elle-même : *« sans quoi le déport ne promet que la mise
//! en attente »*. Un agent connu mais **injoignable** ne rend pas le déport
//! impossible — il le rend incertain. [`Issue::Deporter`] porte donc `joignable`,
//! et le dépôt écrit la vérité dans son `parce_que` au lieu de laisser croire
//! que c'est parti. Déposer en promettant est pire que refuser.
//!
//! ## « Prévenue à l'aboutissement »
//!
//! Une action aboutie mais non annoncée est un travail fait dont personne ne sait
//! rien — du point de vue de l'utilisateur, ça ne vaut pas mieux qu'un échec.
//! D'où [`a_annoncer`] : les couches hautes viennent demander ce qu'il reste à
//! annoncer, comme pour le journal (S45). Aucun rappel, aucun auditeur.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Au-delà de ce silence, un agent n'est plus considéré comme joignable.
///
/// **Constante déclarée** (S34) : une fenêtre calculée sur les délais observés
/// s'allongerait à mesure que les agents deviennent lents à répondre, jusqu'à
/// déclarer joignable un agent éteint.
pub const FENETRE_JOIGNABLE_SECONDES: i64 = 300;

pub const EN_ATTENTE: &str = "en-attente";
pub const PRISE: &str = "prise";
pub const ABOUTIE: &str = "aboutie";
pub const ECHOUEE: &str = "echouee";

/// Un agent dont on sait qu'il existe, et ce qu'il sait faire.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct AgentConnu {
    pub uid: String,
    pub nom: String,
    pub deploiement: String,
    /// `runner,coffre,disque` — liste, pas colonnes : en ajouter une ne doit pas
    /// demander de migration.
    pub capacites: String,
    pub dernier_contact: Option<String>,
    pub cree_le: String,
}

impl AgentConnu {
    pub fn sait(&self, capacite: &str) -> bool {
        self.capacites
            .split(',')
            .map(str::trim)
            .any(|c| c == capacite.trim())
    }
}

/// Ce qu'il faut pour annoncer un agent.
#[derive(Debug, Clone, Deserialize)]
pub struct NouvelAgent {
    pub uid: String,
    pub nom: String,
    pub deploiement: String,
    pub capacites: Vec<String>,
}

/// Enregistre (ou met à jour) un agent connu.
///
/// **Déclarer n'est pas donner signe de vie** : `dernier_contact` reste vide
/// jusqu'à ce que l'agent se manifeste ([`signaler_presence`]). Le confondre
/// ferait de tout agent déclaré un agent joignable, et le déport promettrait
/// exactement ce que l'idéation dit qu'il ne peut pas promettre.
pub async fn declarer_agent(db: &Db, nouveau: &NouvelAgent) -> AppResult<AgentConnu> {
    let uid = nouveau.uid.trim();
    if uid.is_empty() {
        return Err(anyhow::anyhow!("un agent se nomme par un uid : sinon on déporte vers personne").into());
    }
    sqlx::query(
        "INSERT INTO agent_connu (uid, nom, deploiement, capacites) \
         VALUES (?, ?, ?, ?) \
         ON CONFLICT(uid) DO UPDATE SET \
           nom = excluded.nom, deploiement = excluded.deploiement, \
           capacites = excluded.capacites",
    )
    .bind(uid)
    .bind(nouveau.nom.trim())
    .bind(nouveau.deploiement.trim())
    .bind(nouveau.capacites.join(","))
    .execute(db)
    .await?;
    agent(db, uid)
        .await?
        .ok_or_else(|| anyhow::anyhow!("agent introuvable après déclaration").into())
}

/// Note qu'un agent vient de donner signe de vie.
pub async fn signaler_presence(db: &Db, uid: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE agent_connu SET dernier_contact = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE uid = ?",
    )
    .bind(uid.trim())
    .execute(db)
    .await?;
    Ok(())
}

/// Un agent par son uid.
pub async fn agent(db: &Db, uid: &str) -> AppResult<Option<AgentConnu>> {
    let a = sqlx::query_as::<_, AgentConnu>(
        "SELECT uid, nom, deploiement, capacites, dernier_contact, cree_le \
         FROM agent_connu WHERE uid = ?",
    )
    .bind(uid.trim())
    .fetch_optional(db)
    .await?;
    Ok(a)
}

/// Tous les agents connus.
pub async fn agents(db: &Db) -> AppResult<Vec<AgentConnu>> {
    let lignes = sqlx::query_as::<_, AgentConnu>(
        "SELECT uid, nom, deploiement, capacites, dernier_contact, cree_le \
         FROM agent_connu ORDER BY nom",
    )
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Cet agent a-t-il donné signe de vie récemment ?
///
/// La fenêtre est calculée par le magasin (`strftime`) : lire l'heure est situé
/// (S37).
pub async fn joignable(db: &Db, uid: &str) -> AppResult<bool> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM agent_connu WHERE uid = ? AND dernier_contact IS NOT NULL \
           AND dernier_contact >= strftime('%Y-%m-%dT%H:%M:%fZ','now', ?)",
    )
    .bind(uid.trim())
    .bind(format!("-{FENETRE_JOIGNABLE_SECONDES} seconds"))
    .fetch_one(db)
    .await?;
    Ok(n > 0)
}

// ── Les trois issues ────────────────────────────────────────────────────────

/// Ce qu'on fait d'une action dont la capacité manque ici.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "issue")]
pub enum Issue {
    /// Cet agent en est capable : rien à déporter.
    FaireIci,
    /// Un agent connu en est capable. `joignable` dit s'il a donné signe de vie
    /// récemment — et donc si le déport promet autre chose que l'attente.
    Deporter { agent: String, nom: String, joignable: bool },
    /// **L'exception** : aucun agent connu n'en est capable.
    Masquer { parce_que: String },
}

/// **La déclaration corrigée.** Trois issues, dans cet ordre.
///
/// `capable_ici` vient de l'agent (`archi-capacites`) : le cœur ne sait pas de
/// quoi la machine est capable, il sait seulement ce qu'on lui en dit.
pub async fn issue(db: &Db, capable_ici: bool, capacite: &str) -> AppResult<Issue> {
    if capable_ici {
        return Ok(Issue::FaireIci);
    }
    let capables: Vec<AgentConnu> = agents(db)
        .await?
        .into_iter()
        .filter(|a| a.sait(capacite))
        .collect();

    // Le plus récemment vu d'abord : à capacité égale, on déporte vers celui qui
    // a le plus de chances de répondre.
    let mut capables = capables;
    capables.sort_by(|a, b| b.dernier_contact.cmp(&a.dernier_contact));

    match capables.first() {
        Some(a) => Ok(Issue::Deporter {
            joignable: joignable(db, &a.uid).await?,
            agent: a.uid.clone(),
            nom: a.nom.clone(),
        }),
        None => Ok(Issue::Masquer {
            parce_que: format!(
                "aucun agent connu ne sait « {capacite} ». Le masquage est l'exception : \
                 déclare un agent qui en est capable, et l'action partira en file au lieu \
                 de disparaître."
            ),
        }),
    }
}

// ── La file de déport ───────────────────────────────────────────────────────

/// Une action qui attend un agent capable.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct ActionDeportee {
    pub id: i64,
    pub uid: String,
    pub projet_id: i64,
    pub recette: String,
    pub capacite: String,
    pub agent: Option<String>,
    pub statut: String,
    pub resultat: String,
    pub parce_que: String,
    pub annoncee: i64,
    pub cree_le: String,
}

/// **Dépose une action** à destination d'un agent capable.
///
/// Le `parce_que` dit la vérité : si l'agent visé n'est pas joignable, le dépôt
/// ne promet que la mise en attente, et personne ne doit croire autre chose.
pub async fn deposer(
    db: &Db,
    projet_id: i64,
    recette: &str,
    capacite: &str,
    issue: &Issue,
) -> AppResult<ActionDeportee> {
    let (agent, parce_que) = match issue {
        Issue::Deporter { agent, nom, joignable: true } => (
            Some(agent.clone()),
            format!(
                "« {capacite} » manque ici ; « {nom} » en est capable et a donné signe de vie \
                 récemment. L'action part en file à sa destination."
            ),
        ),
        Issue::Deporter { agent, nom, joignable: false } => (
            Some(agent.clone()),
            format!(
                "« {capacite} » manque ici ; « {nom} » en est capable mais **n'a pas donné \
                 signe de vie** depuis plus de {FENETRE_JOIGNABLE_SECONDES} s. Le dépôt ne \
                 promet donc que la mise en attente, pas l'exécution."
            ),
        ),
        Issue::FaireIci => {
            return Err(anyhow::anyhow!(
                "rien à déporter : cet agent est capable de « {capacite} ». Déposer ce qu'on \
                 sait faire ferait attendre une action qui pouvait partir tout de suite."
            )
            .into())
        }
        Issue::Masquer { parce_que } => {
            return Err(anyhow::anyhow!("rien à déporter : {parce_que}").into())
        }
    };

    let res = sqlx::query(
        "INSERT INTO action_deportee (uid, projet_id, recette, capacite, agent, parce_que) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(projet_id)
    .bind(recette.trim())
    .bind(capacite.trim())
    .bind(&agent)
    .bind(&parce_que)
    .execute(db)
    .await?;
    obtenir(db, res.last_insert_rowid())
        .await?
        .ok_or_else(|| anyhow::anyhow!("action introuvable après dépôt").into())
}

/// Une action par son identifiant local.
pub async fn obtenir(db: &Db, id: i64) -> AppResult<Option<ActionDeportee>> {
    let a = sqlx::query_as::<_, ActionDeportee>(
        "SELECT id, uid, projet_id, recette, capacite, agent, statut, resultat, parce_que, \
                annoncee, cree_le FROM action_deportee WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(a)
}

/// La file, filtrée par statut. `statut = None` = tout.
pub async fn file(db: &Db, statut: Option<&str>) -> AppResult<Vec<ActionDeportee>> {
    let lignes = sqlx::query_as::<_, ActionDeportee>(
        "SELECT id, uid, projet_id, recette, capacite, agent, statut, resultat, parce_que, \
                annoncee, cree_le FROM action_deportee \
         WHERE (? IS NULL OR statut = ?) ORDER BY id",
    )
    .bind(statut)
    .bind(statut)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// **Un agent prend la prochaine action qu'il sait faire.**
///
/// Ne prend que ce qui lui est destiné ou ce qui n'est destiné à personne : une
/// action déposée pour un autre reste à lui, sinon deux agents se la
/// disputeraient sans que rien ne les départage.
pub async fn prendre(db: &Db, agent_uid: &str, capacites: &[&str]) -> AppResult<Option<ActionDeportee>> {
    let candidates = file(db, Some(EN_ATTENTE)).await?;
    let Some(action) = candidates.into_iter().find(|a| {
        capacites.contains(&a.capacite.as_str())
            && a.agent.as_deref().is_none_or(|d| d == agent_uid.trim())
    }) else {
        return Ok(None);
    };
    sqlx::query(
        "UPDATE action_deportee SET statut = ?, agent = ?, \
         maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ? AND statut = ?",
    )
    .bind(PRISE)
    .bind(agent_uid.trim())
    .bind(action.id)
    .bind(EN_ATTENTE)
    .execute(db)
    .await?;
    obtenir(db, action.id).await
}

/// Termine une action prise. `annoncee` reste faux : c'est le fait d'avoir
/// prévenu quelqu'un qui le lèvera, pas le fait d'avoir fini.
pub async fn terminer(db: &Db, id: i64, aboutie: bool, resultat: &str) -> AppResult<ActionDeportee> {
    sqlx::query(
        "UPDATE action_deportee SET statut = ?, resultat = ?, \
         maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?",
    )
    .bind(if aboutie { ABOUTIE } else { ECHOUEE })
    .bind(resultat)
    .bind(id)
    .execute(db)
    .await?;
    obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("action inconnue : {id}").into())
}

/// **Ce dont la personne n'a pas encore été prévenue.**
///
/// Terminé *et* non annoncé — les deux, parce qu'une action finie dont personne
/// ne sait rien ne vaut pas mieux qu'un échec. Les couches hautes viennent
/// demander, comme pour le journal (S45).
pub async fn a_annoncer(db: &Db) -> AppResult<Vec<ActionDeportee>> {
    let lignes = sqlx::query_as::<_, ActionDeportee>(
        "SELECT id, uid, projet_id, recette, capacite, agent, statut, resultat, parce_que, \
                annoncee, cree_le FROM action_deportee \
         WHERE annoncee = 0 AND statut IN (?, ?) ORDER BY id",
    )
    .bind(ABOUTIE)
    .bind(ECHOUEE)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Marque qu'on a prévenu.
pub async fn annoncer(db: &Db, id: i64) -> AppResult<()> {
    sqlx::query(
        "UPDATE action_deportee SET annoncee = 1, \
         maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent_de(capacites: &str) -> AgentConnu {
        AgentConnu {
            uid: "a".into(),
            nom: "Poste".into(),
            deploiement: "machine".into(),
            capacites: capacites.into(),
            dernier_contact: None,
            cree_le: String::new(),
        }
    }

    #[test]
    fn la_liste_de_capacites_se_lit_element_par_element() {
        let a = agent_de("runner, coffre");
        assert!(a.sait("runner"));
        assert!(a.sait("coffre"));
        assert!(!a.sait("disque"));
        // Et pas par sous-chaîne : « run » n'est pas « runner ».
        assert!(!a.sait("run"));
    }

    #[test]
    fn un_agent_sans_capacite_ne_sait_rien() {
        assert!(!agent_de("").sait("runner"));
    }

    #[test]
    fn la_fenetre_de_joignabilite_est_une_constante_declaree() {
        assert_eq!(FENETRE_JOIGNABLE_SECONDES, 300);
    }
}
