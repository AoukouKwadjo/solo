//! Reprise après échec partiel — tâche d'idéation `archi-reprise`.
//!
//! « Quand une recette composite échoue en cours de route, **conserver les
//! produits déjà obtenus**, les marquer comme acquis, et **signaler l'exécution
//! comme incomplète**. La reprise repart de l'étage manquant. **Ni tout jeter,
//! ni laisser croire à un succès.** »
//!
//! ## L'échelle : ce qu'il faut monter, dans l'ordre
//!
//! Une recette composite (S24) exige des ingrédients qu'une autre recette
//! produit. [`echelle`] calcule l'ordre des recettes à dérouler pour atteindre
//! le sommet — les producteurs d'abord, la cible en dernier.
//!
//! Le calcul est **fait ici**, dans le cœur, parce que c'est de la décision : il
//! ne lance rien, il constate ce qu'il faudrait lancer. L'exécution vit dans
//! l'agent (S26/S37).
//!
//! ## La reprise n'a besoin d'aucun état
//!
//! C'est la propriété centrale de la session, et elle est presque gratuite : les
//! produits obtenus sont écrits **en mémoire** au fur et à mesure (S26). Au tour
//! suivant, [`echelle`] ne remet donc pas les étages franchis — leur produit est
//! connu — et l'échelle recalculée **repart d'elle-même de l'étage manquant**.
//!
//! Aucun curseur, aucun jeton, rien à nettoyer si la machine s'éteint entre
//! deux. Un test le vérifie en comparant deux échelles autour d'un échec.
//!
//! ## Alors à quoi sert la table ?
//!
//! À l'autre moitié de la phrase : **ne pas laisser croire à un succès**. Un
//! compte rendu qui disparaît quand on ferme la fenêtre laisse croire. La table
//! `execution` est une **trace**, pas un mécanisme — et on **ajoute** une ligne
//! par tentative au lieu de remplacer : savoir qu'une composition a échoué trois
//! fois au même étage vaut plus que de savoir qu'elle a échoué la dernière fois.

use serde::Serialize;
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

pub const COMPLETE: &str = "complete";
pub const INCOMPLETE: &str = "incomplete";

/// Un compte rendu de tentative.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct Execution {
    pub id: i64,
    pub uid: String,
    pub projet_id: i64,
    pub recette: String,
    pub statut: String,
    pub etages_faits: i64,
    pub etages_total: i64,
    /// L'étage où ça s'est arrêté. `None` = tout est passé.
    pub etage_manquant: Option<String>,
    pub parce_que: String,
    /// Les concepts obtenus et conservés, séparés par des virgules.
    pub acquis: String,
    pub cree_le: String,
}

impl Execution {
    pub fn complete(&self) -> bool {
        self.statut == COMPLETE
    }

    /// Les concepts acquis, relus en liste.
    pub fn acquis(&self) -> Vec<String> {
        self.acquis
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    }
}

/// Ce qu'il faut consigner à la fin d'une tentative.
#[derive(Debug, Clone, Default)]
pub struct Compte {
    pub recette: String,
    pub etages_faits: usize,
    pub etages_total: usize,
    pub etage_manquant: Option<String>,
    pub parce_que: String,
    pub acquis: Vec<String>,
}

/// **Consigne une tentative.** Une ligne de plus, jamais un remplacement.
pub async fn consigner(db: &Db, projet_id: i64, compte: &Compte) -> AppResult<Execution> {
    let statut = if compte.etage_manquant.is_none() {
        COMPLETE
    } else {
        INCOMPLETE
    };
    let res = sqlx::query(
        "INSERT INTO execution (uid, projet_id, recette, statut, etages_faits, etages_total, \
                                etage_manquant, parce_que, acquis) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(projet_id)
    .bind(&compte.recette)
    .bind(statut)
    .bind(compte.etages_faits as i64)
    .bind(compte.etages_total as i64)
    .bind(&compte.etage_manquant)
    .bind(&compte.parce_que)
    .bind(compte.acquis.join(","))
    .execute(db)
    .await?;
    obtenir(db, res.last_insert_rowid())
        .await?
        .ok_or_else(|| anyhow::anyhow!("compte rendu introuvable après écriture").into())
}

/// Un compte rendu par son identifiant local.
pub async fn obtenir(db: &Db, id: i64) -> AppResult<Option<Execution>> {
    let e = sqlx::query_as::<_, Execution>(
        "SELECT id, uid, projet_id, recette, statut, etages_faits, etages_total, \
                etage_manquant, parce_que, acquis, cree_le FROM execution WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(e)
}

/// Les tentatives d'un projet, la plus récente d'abord.
pub async fn historique(db: &Db, projet_id: i64, recette: Option<&str>) -> AppResult<Vec<Execution>> {
    let lignes = sqlx::query_as::<_, Execution>(
        "SELECT id, uid, projet_id, recette, statut, etages_faits, etages_total, \
                etage_manquant, parce_que, acquis, cree_le FROM execution \
         WHERE projet_id = ? AND (? IS NULL OR recette = ?) ORDER BY id DESC",
    )
    .bind(projet_id)
    .bind(recette)
    .bind(recette)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Les compositions restées en chemin, tous projets confondus. Ce que
/// « signaler l'exécution comme incomplète » veut dire concrètement.
pub async fn incompletes(db: &Db, projet_id: Option<i64>) -> AppResult<Vec<Execution>> {
    let lignes = sqlx::query_as::<_, Execution>(
        "SELECT id, uid, projet_id, recette, statut, etages_faits, etages_total, \
                etage_manquant, parce_que, acquis, cree_le FROM execution \
         WHERE statut = ? AND (? IS NULL OR projet_id = ?) ORDER BY id DESC",
    )
    .bind(INCOMPLETE)
    .bind(projet_id)
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

// ── L'échelle ───────────────────────────────────────────────────────────────

/// Un barreau : une recette à dérouler, et pourquoi elle est là.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Barreau {
    pub recette: String,
    pub produit: String,
    /// L'étage : 0 = la cible, 1 = ce qu'elle attend, etc.
    pub etage: usize,
    pub parce_que: String,
}

/// **Ce qu'il faut monter pour atteindre cette recette**, les producteurs
/// d'abord, la cible en dernier.
///
/// Un ingrédient déjà connu (et frais, S30) n'ajoute aucun barreau : c'est ce
/// qui fait que la reprise repart de l'étage manquant **sans aucun état**.
///
/// Bornée par [`crate::fournisseur::PROFONDEUR_MAX`] et par un ensemble de
/// visités : les cycles sont déjà refusés à l'écriture (S25), c'est une ceinture
/// de plus. Une échelle qui boucle serait une exécution qui ne finit pas.
pub async fn echelle(db: &Db, projet_id: i64, code: &str) -> AppResult<Vec<Barreau>> {
    let mut barreaux: Vec<Barreau> = Vec::new();
    let mut vus: std::collections::BTreeSet<String> = Default::default();
    monter(db, projet_id, code.trim(), 0, &mut vus, &mut barreaux).await?;
    // Les producteurs d'abord : on a construit du sommet vers le bas.
    barreaux.sort_by(|a, b| b.etage.cmp(&a.etage).then_with(|| a.recette.cmp(&b.recette)));
    Ok(barreaux)
}

/// Descente récursive. `Pin<Box<…>>` parce qu'une `async fn` ne peut pas
/// s'appeler elle-même sans boîte — et parce qu'ajouter une dépendance pour ça
/// serait cher payé.
fn monter<'a>(
    db: &'a Db,
    projet_id: i64,
    code: &'a str,
    etage: usize,
    vus: &'a mut std::collections::BTreeSet<String>,
    barreaux: &'a mut Vec<Barreau>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = AppResult<()>> + Send + 'a>> {
    Box::pin(async move {
        if etage > crate::fournisseur::PROFONDEUR_MAX || !vus.insert(code.to_string()) {
            return Ok(());
        }
        let etat = crate::recette::etat(db, projet_id, code).await?;
        barreaux.push(Barreau {
            recette: etat.recette.clone(),
            produit: etat.produit.clone(),
            etage,
            parce_que: if etage == 0 {
                "la recette visée".to_string()
            } else {
                format!("produit « {} », qui manque plus haut", etat.produit)
            },
        });

        // Chaque manque **requis** qu'une autre recette sait produire devient un
        // barreau en dessous. Un manque que personne ne produit n'en est pas un :
        // il se demande (S20), il ne se déroule pas.
        for manque in etat.manquants {
            let productrices = crate::recette::productrices_de(db, &manque).await?;
            for p in productrices {
                let sous = p.recette.code.clone();
                monter(db, projet_id, &sous, etage + 1, vus, barreaux).await?;
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_compte_rendu_sans_etage_manquant_est_complet() {
        let e = Execution {
            id: 1,
            uid: "u".into(),
            projet_id: 1,
            recette: "r".into(),
            statut: COMPLETE.into(),
            etages_faits: 2,
            etages_total: 2,
            etage_manquant: None,
            parce_que: String::new(),
            acquis: "a, b".into(),
            cree_le: String::new(),
        };
        assert!(e.complete());
        assert_eq!(e.acquis(), vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn aucun_acquis_ne_donne_pas_une_liste_d_une_chaine_vide() {
        let e = Execution {
            id: 1,
            uid: "u".into(),
            projet_id: 1,
            recette: "r".into(),
            statut: INCOMPLETE.into(),
            etages_faits: 0,
            etages_total: 2,
            etage_manquant: Some("socle".into()),
            parce_que: "…".into(),
            acquis: String::new(),
            cree_le: String::new(),
        };
        assert!(!e.complete());
        assert!(e.acquis().is_empty());
    }
}
