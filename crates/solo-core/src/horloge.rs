//! Compteur par magasin, comparaison par inclusion — `archi-sync-compteur`.
//!
//! « Donner à chaque magasin **son propre compteur d'écritures** et comparer des
//! **ensembles plutôt que des dates**. Si l'un contient l'autre, la descendance
//! est établie **sans autorité centrale** ; sinon, la divergence est réelle et
//! mérite d'être signalée. »
//!
//! ## Pourquoi pas des dates
//!
//! Deux machines n'ont pas la même heure, et celle qui retarde perdrait
//! toujours — sans que personne s'en aperçoive, puisque le résultat aurait l'air
//! normal. Un rang est **monotone par magasin** (S36) et ne se compare qu'à
//! lui-même. Une horloge est donc un ensemble : *« voici les écritures que je
//! connais »*.
//!
//! ## Ce que l'inclusion répond, et ce qu'elle ne répond pas
//!
//! | comparaison | ce qu'on en conclut |
//! |---|---|
//! | `a ⊇ b` et `b ⊇ a` | les deux savent la même chose |
//! | `a ⊇ b` seulement | `a` **descend** de `b` : rien n'a été perdu, il suffit de rejouer vers `b` |
//! | ni l'un ni l'autre | **divergence réelle** — les deux ont écrit sans se voir |
//!
//! La quatrième ligne est la seule intéressante, et elle ne dit **pas** qui a
//! raison. C'est délibéré : `archi-sync-conflit-question` en fera une question
//! posée, plutôt qu'une machinerie de résolution qui ne s'exécuterait presque
//! jamais et ne serait donc jamais éprouvée.
//!
//! ## Sans autorité centrale
//!
//! Aucun magasin n'est le serveur. La comparaison est **symétrique** — inverser
//! les arguments inverse la réponse, sans rien d'autre — et aucune fonction de
//! ce module ne prend un magasin « de référence ». Un test refuse d'ailleurs le
//! vocabulaire correspondant.
//!
//! ## Pourquoi l'identité n'est pas dans le contrat de magasin
//!
//! Le contrat n'a que trois verbes, et c'est ce qui laisse la porte ouverte aux
//! magasins pauvres (S36) — un test compte les fonctions du trait. L'identité
//! est donc **portée à côté**, par celui qui ouvre le magasin, plutôt que
//! demandée au magasin lui-même.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::AppResult;
use crate::magasin::Magasin;

/// Ce qu'un magasin connaît : un rang par magasin rencontré, le sien compris.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Horloge {
    /// `magasin → dernier rang connu`. Un magasin absent vaut **0**, pas
    /// « inconnu » : ne rien savoir d'un magasin, c'est n'avoir aucune de ses
    /// écritures.
    pub rangs: BTreeMap<String, i64>,
}

impl Horloge {
    pub fn nouvelle() -> Self {
        Self::default()
    }

    /// Rang connu pour un magasin. **0 par défaut** — voir ci-dessus.
    pub fn rang(&self, magasin: &str) -> i64 {
        self.rangs.get(magasin).copied().unwrap_or(0)
    }

    /// Note un rang, **sans jamais reculer** : une horloge qui redescend
    /// prétendrait avoir oublié des écritures qu'elle a déjà lues.
    pub fn noter(&mut self, magasin: &str, rang: i64) {
        let entree = self.rangs.entry(magasin.to_string()).or_insert(0);
        *entree = (*entree).max(rang);
    }

    /// **L'inclusion** : cette horloge connaît-elle tout ce que l'autre connaît ?
    pub fn contient(&self, autre: &Horloge) -> bool {
        autre.rangs.iter().all(|(m, r)| self.rang(m) >= *r)
    }

    /// Les magasins où l'autre en sait plus — de quoi dire *où* ça diverge, pas
    /// seulement *que* ça diverge.
    pub fn manques(&self, autre: &Horloge) -> Vec<Manque> {
        let mut manques = Vec::new();
        for (m, r) in &autre.rangs {
            let connu = self.rang(m);
            if connu < *r {
                manques.push(Manque {
                    magasin: m.clone(),
                    connu,
                    chez_l_autre: *r,
                });
            }
        }
        manques
    }
}

/// Ce qu'une horloge ignore d'une autre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Manque {
    pub magasin: String,
    pub connu: i64,
    pub chez_l_autre: i64,
}

/// Ce que la comparaison de deux horloges établit. **Quatre issues, et aucune ne
/// désigne un gagnant.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Relation {
    /// Les deux savent la même chose.
    Identiques,
    /// La première contient la seconde : elle en descend.
    Descend,
    /// La seconde contient la première.
    Ascend,
    /// Chacune a des écritures que l'autre ignore. **Le seul cas intéressant.**
    Divergentes,
}

/// Le verdict complet : la relation, et de quoi la comprendre.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub relation: Relation,
    /// Ce que la première ignore de la seconde.
    pub manque_ici: Vec<Manque>,
    /// Ce que la seconde ignore de la première.
    pub manque_la_bas: Vec<Manque>,
    pub parce_que: String,
}

/// **Compare deux horloges par inclusion.** Aucune date, aucun arbitre.
pub fn comparer(a: &Horloge, b: &Horloge) -> Verdict {
    let a_contient_b = a.contient(b);
    let b_contient_a = b.contient(a);
    let manque_ici = a.manques(b);
    let manque_la_bas = b.manques(a);

    let (relation, parce_que) = match (a_contient_b, b_contient_a) {
        (true, true) => (
            Relation::Identiques,
            "les deux horloges connaissent exactement les mêmes écritures.".to_string(),
        ),
        (true, false) => (
            Relation::Descend,
            format!(
                "la première contient tout ce que connaît la seconde, et {} écriture(s) \
                 de plus : la descendance est établie, il suffit de rejouer vers la seconde.",
                manque_la_bas.len()
            ),
        ),
        (false, true) => (
            Relation::Ascend,
            format!(
                "la seconde contient tout ce que connaît la première, et {} écriture(s) \
                 de plus : rejouer vers la première suffit.",
                manque_ici.len()
            ),
        ),
        (false, false) => (
            Relation::Divergentes,
            format!(
                "chacune a écrit sans voir l'autre : {} magasin(s) en avance ici, {} là-bas. \
                 La divergence est réelle — elle se tranche en la présentant, pas en \
                 devinant qui a raison.",
                manque_la_bas.len(),
                manque_ici.len()
            ),
        ),
    };

    Verdict {
        relation,
        manque_ici,
        manque_la_bas,
        parce_que,
    }
}

/// Les magasins que les deux horloges connaissent, réunis. Sert à présenter la
/// divergence sans en oublier un côté.
pub fn magasins(a: &Horloge, b: &Horloge) -> BTreeSet<String> {
    a.rangs.keys().chain(b.rangs.keys()).cloned().collect()
}

// ── Le compteur du magasin local ────────────────────────────────────────────

/// **L'identité de ce magasin-ci.** Créée une fois, jamais réattribuée — c'est
/// la même règle que pour tout `uid` depuis `archi-id-interne`.
pub async fn identite(db: &Db) -> AppResult<String> {
    if let Some(uid) = sqlx::query_scalar::<_, String>(
        "SELECT magasin FROM horloge WHERE local = 1",
    )
    .fetch_optional(db)
    .await?
    {
        return Ok(uid);
    }
    let uid = crate::identite::nouvel_uid();
    sqlx::query("INSERT INTO horloge (magasin, rang, local) VALUES (?, 0, 1)")
        .bind(&uid)
        .execute(db)
        .await?;
    Ok(uid)
}

/// Note ce qu'on a lu d'un magasin — le sien ou un autre.
pub async fn noter(db: &Db, magasin: &str, rang: i64) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO horloge (magasin, rang) VALUES (?, ?) \
         ON CONFLICT(magasin) DO UPDATE SET \
           rang = MAX(rang, excluded.rang), \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(magasin)
    .bind(rang.max(0))
    .execute(db)
    .await?;
    Ok(())
}

/// **L'horloge de ce magasin**, rafraîchie depuis son propre journal.
///
/// La lecture est **incrémentale** : on ne relit que ce qui a été consigné
/// depuis le dernier rang connu, par le troisième verbe du contrat. Relire tout
/// le journal à chaque comparaison serait exactement la « comparaison d'états »
/// que `archi-sync-journal` remplace.
pub async fn horloge(db: &Db, magasin: &dyn Magasin) -> AppResult<Horloge> {
    let moi = identite(db).await?;

    let lignes: Vec<(String, i64)> = sqlx::query_as("SELECT magasin, rang FROM horloge")
        .fetch_all(db)
        .await?;
    let mut h = Horloge::nouvelle();
    for (m, r) in lignes {
        h.noter(&m, r);
    }

    let depuis = h.rang(&moi);
    let neuf = magasin
        .journal(if depuis > 0 { Some(depuis) } else { None })
        .await?;
    if let Some(dernier) = neuf.iter().map(|t| t.rang).max() {
        h.noter(&moi, dernier);
        noter(db, &moi, dernier).await?;
    }
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(paires: &[(&str, i64)]) -> Horloge {
        let mut h = Horloge::nouvelle();
        for (m, r) in paires {
            h.noter(m, *r);
        }
        h
    }

    #[test]
    fn un_magasin_inconnu_vaut_zero_pas_inconnu() {
        let a = h(&[("A", 3)]);
        assert_eq!(a.rang("B"), 0);
        // Donc A contient une horloge vide : ne rien savoir n'est pas un
        // désaccord.
        assert!(a.contient(&Horloge::nouvelle()));
    }

    #[test]
    fn l_inclusion_etablit_la_descendance() {
        let ancien = h(&[("A", 3)]);
        let recent = h(&[("A", 5), ("B", 2)]);
        assert_eq!(comparer(&recent, &ancien).relation, Relation::Descend);
        assert_eq!(comparer(&ancien, &recent).relation, Relation::Ascend);
    }

    #[test]
    fn la_divergence_est_reelle_quand_aucune_ne_contient_l_autre() {
        let a = h(&[("A", 5), ("B", 1)]);
        let b = h(&[("A", 3), ("B", 4)]);
        let v = comparer(&a, &b);
        assert_eq!(v.relation, Relation::Divergentes);
        // Et elle dit **où** ça diverge, pas seulement que ça diverge.
        assert_eq!(v.manque_ici.len(), 1);
        assert_eq!(v.manque_ici[0].magasin, "B");
        assert_eq!(v.manque_la_bas[0].magasin, "A");
    }

    #[test]
    fn une_horloge_ne_recule_jamais() {
        let mut a = h(&[("A", 7)]);
        a.noter("A", 2);
        assert_eq!(a.rang("A"), 7, "oublier des écritures déjà lues serait un mensonge");
    }

    #[test]
    fn la_comparaison_est_symetrique() {
        let a = h(&[("A", 5)]);
        let b = h(&[("A", 5)]);
        assert_eq!(comparer(&a, &b).relation, Relation::Identiques);
        assert_eq!(comparer(&b, &a).relation, Relation::Identiques);
    }
}
