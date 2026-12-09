//! La file des commandes proposées par un appareil, en attente de
//! confirmation sur la machine.
//!
//! ## Proposer n'est pas exécuter
//!
//! Un téléphone jumelé n'a ni runner, ni disque, ni coffre. Quand la personne y
//! fait un geste qui en demande un (lancer, committer, pousser…), l'agent ne le
//! refuse plus : il le **range ici**, et rien ne s'exécute tant que quelqu'un,
//! devant la machine, ne l'a pas confirmé (`security.md` §6). La confirmation
//! rejoue la commande **telle qu'elle a été proposée** — mêmes arguments, et ce
//! sont eux que l'écran montre.
//!
//! Ce module ne fait que tenir la file. Qui peut proposer, et ce qui s'exécute à
//! la confirmation, l'agent le décide.

use serde::Serialize;
use serde_json::Value;
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

pub const A_CONFIRMER: &str = "a-confirmer";
pub const REFUSEE: &str = "refusee";
pub const EXECUTEE: &str = "executee";
pub const ECHOUEE: &str = "echouee";

/// Une commande proposée, et ce qu'il en est advenu.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct CommandeEnAttente {
    pub id: i64,
    pub appareil_id: Option<i64>,
    pub appareil: String,
    pub projet_id: Option<i64>,
    pub commande: String,
    /// Les arguments, en JSON — exactement ce qui sera exécuté.
    pub arguments: String,
    pub libelle: String,
    pub capacite: String,
    pub statut: String,
    pub resultat: String,
    pub cree_le: String,
    pub decide_le: Option<String>,
}

/// Ce qu'un appareil propose.
pub struct Proposition<'a> {
    pub appareil_id: i64,
    pub appareil: &'a str,
    pub projet_id: Option<i64>,
    pub commande: &'a str,
    pub arguments: &'a Value,
    pub libelle: &'a str,
    pub capacite: &'a str,
}

const COLONNES: &str = "id, appareil_id, appareil, projet_id, commande, arguments, libelle, capacite, \
                        statut, resultat, cree_le, decide_le";

/// Range une proposition. Elle attend une confirmation, jamais plus. Un projet
/// inconnu (supprimé entre-temps) ne la fait pas perdre : elle est rangée sans
/// projet.
pub async fn proposer(db: &Db, p: &Proposition<'_>) -> AppResult<CommandeEnAttente> {
    let libelle = p.libelle.trim();
    if libelle.is_empty() {
        return Err(anyhow::anyhow!(
            "une commande proposée se nomme : sans libellé, la personne devant la machine ne saurait pas ce qu'elle confirme"
        )
        .into());
    }
    let id = sqlx::query(
        "INSERT INTO commande_en_attente (appareil_id, appareil, projet_id, commande, arguments, libelle, capacite) \
         VALUES (?, ?, (SELECT id FROM projet WHERE id = ?), ?, ?, ?, ?)",
    )
    .bind(p.appareil_id)
    .bind(p.appareil)
    .bind(p.projet_id)
    .bind(p.commande)
    .bind(p.arguments.to_string())
    .bind(libelle)
    .bind(p.capacite)
    .execute(db)
    .await?
    .last_insert_rowid();
    obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("commande introuvable après dépôt").into())
}

pub async fn obtenir(db: &Db, id: i64) -> AppResult<Option<CommandeEnAttente>> {
    Ok(sqlx::query_as::<_, CommandeEnAttente>(&format!(
        "SELECT {COLONNES} FROM commande_en_attente WHERE id = ?"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?)
}

/// La file : ce qui attend d'abord (le plus ancien en tête), puis ce qui a été
/// décidé (le plus récent en tête), borné aux 100 dernières décisions.
pub async fn lister(db: &Db) -> AppResult<Vec<CommandeEnAttente>> {
    let mut attente = sqlx::query_as::<_, CommandeEnAttente>(&format!(
        "SELECT {COLONNES} FROM commande_en_attente WHERE statut = ? ORDER BY id"
    ))
    .bind(A_CONFIRMER)
    .fetch_all(db)
    .await?;
    let decidees = sqlx::query_as::<_, CommandeEnAttente>(&format!(
        "SELECT {COLONNES} FROM commande_en_attente WHERE statut <> ? ORDER BY id DESC LIMIT 100"
    ))
    .bind(A_CONFIRMER)
    .fetch_all(db)
    .await?;
    attente.extend(decidees);
    Ok(attente)
}

/// Combien attendent une confirmation.
pub async fn a_confirmer(db: &Db) -> AppResult<i64> {
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM commande_en_attente WHERE statut = ?")
        .bind(A_CONFIRMER)
        .fetch_one(db)
        .await?)
}

/// Prend une commande pour l'exécuter : elle doit encore attendre. Rendue telle
/// qu'elle a été proposée.
pub async fn a_executer(db: &Db, id: i64) -> AppResult<CommandeEnAttente> {
    let c = obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("aucune commande ne porte cet identifiant"))?;
    if c.statut != A_CONFIRMER {
        return Err(anyhow::anyhow!("cette commande a déjà été décidée ({})", c.statut).into());
    }
    Ok(c)
}

/// Clôt une commande : refusée, exécutée ou échouée. Une décision ne se refait
/// pas — confirmer deux fois ne relance rien.
pub async fn decider(db: &Db, id: i64, statut: &str, resultat: &str) -> AppResult<CommandeEnAttente> {
    if ![REFUSEE, EXECUTEE, ECHOUEE].contains(&statut) {
        return Err(anyhow::anyhow!("statut de décision inconnu : {statut}").into());
    }
    let n = sqlx::query(
        "UPDATE commande_en_attente SET statut = ?, resultat = ?, \
         decide_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ? AND statut = ?",
    )
    .bind(statut)
    .bind(resultat)
    .bind(id)
    .bind(A_CONFIRMER)
    .execute(db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(anyhow::anyhow!("cette commande n'attend plus de décision").into());
    }
    obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("commande introuvable").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn appareil(db: &Db) -> i64 {
        crate::appareil::jumeler(db, "Téléphone").await.unwrap().appareil.id
    }

    #[tokio::test]
    async fn une_proposition_attend_puis_se_decide_une_seule_fois() {
        let db = crate::db::connect_test().await;
        let id_app = appareil(&db).await;
        let args = serde_json::json!({ "commande": "git push", "cwd": "C:/p" });
        let c = proposer(
            &db,
            &Proposition {
                appareil_id: id_app,
                appareil: "Téléphone",
                projet_id: None,
                commande: "executer_commande",
                arguments: &args,
                libelle: "Pousser",
                capacite: "runner",
            },
        )
        .await
        .unwrap();
        assert_eq!(c.statut, A_CONFIRMER);
        assert_eq!(serde_json::from_str::<Value>(&c.arguments).unwrap(), args);
        assert_eq!(a_confirmer(&db).await.unwrap(), 1);

        assert_eq!(a_executer(&db, c.id).await.unwrap().commande, "executer_commande");
        let d = decider(&db, c.id, EXECUTEE, "ok").await.unwrap();
        assert_eq!(d.statut, EXECUTEE);
        assert!(d.decide_le.is_some());

        assert!(a_executer(&db, c.id).await.is_err(), "déjà décidée");
        assert!(decider(&db, c.id, REFUSEE, "").await.is_err(), "une décision ne se refait pas");
        assert_eq!(a_confirmer(&db).await.unwrap(), 0);
        assert_eq!(lister(&db).await.unwrap().len(), 1, "la trace reste");
    }

    #[tokio::test]
    async fn sans_libelle_rien_n_est_range() {
        let db = crate::db::connect_test().await;
        let id_app = appareil(&db).await;
        let r = proposer(
            &db,
            &Proposition {
                appareil_id: id_app,
                appareil: "Téléphone",
                projet_id: None,
                commande: "lancer_app",
                arguments: &Value::Null,
                libelle: "  ",
                capacite: "runner",
            },
        )
        .await;
        assert!(r.is_err());
    }
}
