//! Quotas de rangement et de poids — tâche d'idéation `archi-quota-assets`.
//!
//! « Poser **deux quotas de natures distinctes** sur les fichiers confiés. Le
//! quota de **rangement** borne l'arborescence — nombre de dossiers et d'entrées
//! par dossier — et se compte en **entrées, jamais en fichiers**, sans quoi un
//! seul lot de maquettes l'épuiserait. Le quota de **poids** borne la taille, par
//! fichier et au total, car une arborescence parfaitement rangée peut peser des
//! gigaoctets.
//!
//! Chacun s'applique à **deux seuils** : au-delà du premier on prévient et ça
//! passe, au-delà du second on **refuse à l'écriture** — jamais une surprise
//! découverte plus tard, conformément à la discipline déjà appliquée aux
//! concepts inconnus et aux cycles de composition. »
//!
//! ## Deux natures, et il en faut vraiment deux
//!
//! Un seul quota ne peut pas tenir les deux bouts : une arborescence
//! parfaitement rangée peut peser des gigaoctets, et mille petits fichiers bien
//! légers rendent un dossier illisible. Les deux problèmes n'ont ni la même
//! cause ni la même solution — l'un se règle en rangeant, l'autre en élaguant
//! (S53).
//!
//! ## « En entrées, jamais en fichiers »
//!
//! C'est la précision qui fait tout le quota de rangement. Un lot de quarante
//! maquettes déposé dans un dossier compte pour **une** entrée là où on le
//! range, et pour quarante **à l'intérieur**. Compter en fichiers ferait
//! épuiser le quota par un seul envoi légitime, et l'outil deviendrait
//! inutilisable au moment précis où il sert.
//!
//! ## Deux seuils, et le second refuse **à l'écriture**
//!
//! Le premier prévient et laisse passer : une trace est consignée
//! (`anomalie`, genre [`QUOTA_APPROCHE`]), et le fichier entre. Le second
//! refuse, et il refuse **au moment de l'écriture** — la même discipline que le
//! concept inconnu (S15) ou le cycle de composition (S25). Découvrir la limite
//! plus tard, c'est la découvrir quand il est trop tard pour s'organiser.

use serde::Serialize;

use crate::db::Db;
use crate::error::AppResult;

/// Genre d'anomalie consigné quand le premier seuil est franchi.
pub const QUOTA_APPROCHE: &str = "quota-approche";

// ── Les seuils. Constantes déclarées (S34), jamais dérivées d'une mesure ────

/// Dossiers sous `.solo/assets/` — on prévient.
pub const DOSSIERS_PREVIENT: i64 = 12;
/// Dossiers — on refuse.
pub const DOSSIERS_REFUSE: i64 = 20;
/// Entrées dans un même dossier — on prévient.
pub const ENTREES_PREVIENT: i64 = 50;
/// Entrées dans un même dossier — on refuse.
pub const ENTREES_REFUSE: i64 = 100;

/// Poids d'un fichier — on prévient (5 Mo).
pub const POIDS_FICHIER_PREVIENT: i64 = 5 * 1024 * 1024;
/// Poids d'un fichier — on refuse (25 Mo).
pub const POIDS_FICHIER_REFUSE: i64 = 25 * 1024 * 1024;
/// Poids total des fichiers confiés d'un projet — on prévient (100 Mo).
pub const POIDS_TOTAL_PREVIENT: i64 = 100 * 1024 * 1024;
/// Poids total — on refuse (250 Mo).
pub const POIDS_TOTAL_REFUSE: i64 = 250 * 1024 * 1024;

/// Ce qu'un contrôle a donné.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "verdict")]
pub enum Verdict {
    /// Sous les deux seuils : rien à dire.
    Passe,
    /// Au-delà du premier : **ça passe**, et on prévient.
    Previent { alertes: Vec<String> },
    /// Au-delà du second : refusé, **à l'écriture**.
    Refuse { parce_que: String },
}

/// Où en est un projet, quota par quota. Publié tel quel : un quota qu'on ne
/// peut pas consulter ne se découvre qu'en le dépassant.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Etat {
    pub dossiers: i64,
    pub dossiers_previent: i64,
    pub dossiers_refuse: i64,
    /// Entrées **à la racine** de `.solo/assets/` : les fichiers posés
    /// directement, plus **un** par sous-dossier. C'est ce nombre que ranger un
    /// lot protège.
    pub entrees_racine: i64,
    /// Le dossier le plus rempli, et son compte — **en entrées**.
    pub entrees_max: i64,
    pub entrees_previent: i64,
    pub entrees_refuse: i64,
    pub poids_total: i64,
    pub poids_total_previent: i64,
    pub poids_total_refuse: i64,
}

/// Le dossier d'un emplacement, sous `.solo/assets/`, et son entrée.
///
/// « Entrée » au sens du rangement : ce qui apparaît directement dans un
/// dossier. Un fichier posé dans `lot-maquettes/` est **une** entrée de
/// `lot-maquettes`, et le dossier `lot-maquettes` est **une** entrée de la
/// racine — quel que soit le nombre de fichiers dedans.
fn dossier_de(chemin: &str) -> String {
    let relatif = chemin
        .strip_prefix(crate::asset::DOSSIER)
        .unwrap_or(chemin)
        .trim_start_matches('/');
    match relatif.split_once('/') {
        Some((dossier, _)) => dossier.to_string(),
        None => String::new(),
    }
}

/// Compte les entrées **de la racine** : les fichiers posés directement, plus
/// **un** par sous-dossier.
fn entrees_racine(chemins: &[String]) -> i64 {
    let mut vues: std::collections::BTreeSet<String> = Default::default();
    for c in chemins {
        let d = dossier_de(c);
        vues.insert(if d.is_empty() { c.clone() } else { d });
    }
    vues.len() as i64
}

/// Compte les entrées **d'un dossier donné**. La racine se compte à part : c'est
/// le seul endroit où un sous-dossier vaut une entrée.
fn entrees_du_dossier(chemins: &[String], dossier: &str) -> i64 {
    if dossier.is_empty() {
        return entrees_racine(chemins);
    }
    chemins.iter().filter(|c| dossier_de(c) == dossier).count() as i64
}

/// Où en sont les quotas de ce projet.
pub async fn etat(db: &Db, projet_id: i64) -> AppResult<Etat> {
    let assets = crate::asset::lister(db, projet_id).await?;
    let chemins: Vec<String> = assets.iter().map(|a| a.chemin.clone()).collect();

    let dossiers: std::collections::BTreeSet<String> = chemins
        .iter()
        .map(|c| dossier_de(c))
        .filter(|d| !d.is_empty())
        .collect();

    // Le dossier le plus rempli — c'est lui qui décide, pas la moyenne : un
    // dossier illisible ne se rattrape pas par dix dossiers vides.
    let mut par_dossier: std::collections::BTreeMap<String, i64> = Default::default();
    for c in &chemins {
        *par_dossier.entry(dossier_de(c)).or_insert(0) += 1;
    }
    let entrees_max = par_dossier
        .iter()
        .map(|(d, n)| if d.is_empty() { entrees_racine(&chemins) } else { *n })
        .max()
        .unwrap_or(0)
        .max(entrees_racine(&chemins));

    Ok(Etat {
        entrees_racine: entrees_racine(&chemins),
        dossiers: dossiers.len() as i64,
        dossiers_previent: DOSSIERS_PREVIENT,
        dossiers_refuse: DOSSIERS_REFUSE,
        entrees_max,
        entrees_previent: ENTREES_PREVIENT,
        entrees_refuse: ENTREES_REFUSE,
        poids_total: assets.iter().map(|a| a.taille).sum(),
        poids_total_previent: POIDS_TOTAL_PREVIENT,
        poids_total_refuse: POIDS_TOTAL_REFUSE,
    })
}

fn en_mo(octets: i64) -> String {
    format!("{:.1} Mo", octets as f64 / (1024.0 * 1024.0))
}

/// **Le contrôle, à l'écriture.**
///
/// `chemin` est l'emplacement que le fichier aurait, `taille` son poids. Rien
/// n'est écrit ici : la fonction constate, et l'appelant refuse.
pub async fn verifier(
    db: &Db,
    projet_id: i64,
    chemin: &str,
    taille: i64,
) -> AppResult<Verdict> {
    let etat = etat(db, projet_id).await?;
    let deja = crate::asset::obtenir(db, projet_id, chemin).await?;
    // Remplacer un fichier existant ne crée ni entrée ni dossier, et son
    // ancien poids s'en va : un quota qui compterait les deux versions
    // interdirait de corriger une maquette trop lourde par une plus légère.
    let ancien_poids = deja.as_ref().map(|a| a.taille).unwrap_or(0);
    let nouveau = deja.is_none();
    let dossier = dossier_de(chemin);

    // ── Le second seuil : on refuse, ici et maintenant ──────────────────────
    if taille > POIDS_FICHIER_REFUSE {
        return Ok(Verdict::Refuse {
            parce_que: format!(
                "« {} » pèse {} : au-delà de {}, un fichier n'entre pas. Ce n'est pas une \
                 surprise à découvrir plus tard — c'est refusé maintenant, pendant qu'il \
                 est encore temps de le réduire ou de le ranger ailleurs.",
                chemin,
                en_mo(taille),
                en_mo(POIDS_FICHIER_REFUSE)
            ),
        });
    }
    let total_apres = etat.poids_total - ancien_poids + taille;
    if total_apres > POIDS_TOTAL_REFUSE {
        return Ok(Verdict::Refuse {
            parce_que: format!(
                "les fichiers confiés de ce projet pèseraient {} : au-delà de {}, on \
                 n'ajoute plus. Élaguer ce qui ne sert plus fera de la place \
                 (archi-extraction-utile).",
                en_mo(total_apres),
                en_mo(POIDS_TOTAL_REFUSE)
            ),
        });
    }
    if nouveau && !dossier.is_empty() && etat.dossiers >= DOSSIERS_REFUSE {
        return Ok(Verdict::Refuse {
            parce_que: format!(
                "ce projet range déjà ses fichiers dans {} dossiers : au-delà de \
                 {DOSSIERS_REFUSE}, l'arborescence cesse d'aider. Range dans un dossier \
                 existant.",
                etat.dossiers
            ),
        });
    }
    // Le dossier **visé**, pas le plus rempli : un lot saturé ne doit pas
    // interdire de poser un fichier ailleurs.
    let chemins: Vec<String> = crate::asset::lister(db, projet_id)
        .await?
        .into_iter()
        .map(|a| a.chemin)
        .collect();
    let entrees_ici = entrees_du_dossier(&chemins, &dossier);
    if nouveau && entrees_ici >= ENTREES_REFUSE {
        return Ok(Verdict::Refuse {
            parce_que: format!(
                "ce dossier contient déjà {entrees_ici} entrées : au-delà de \
                 {ENTREES_REFUSE}, plus personne n'y retrouve rien. Range le lot dans un \
                 sous-dossier — un lot rangé compte pour **une** entrée."
            ),
        });
    }

    // ── Le premier seuil : on prévient, et ça passe ─────────────────────────
    let mut alertes = Vec::new();
    if taille > POIDS_FICHIER_PREVIENT {
        alertes.push(format!(
            "« {chemin} » pèse {} (au-delà de {}). Il entre, mais il pèsera sur le dépôt \
             à chaque clone.",
            en_mo(taille),
            en_mo(POIDS_FICHIER_PREVIENT)
        ));
    }
    if total_apres > POIDS_TOTAL_PREVIENT {
        alertes.push(format!(
            "les fichiers confiés pèsent {} (au-delà de {}). Le refus est à {}.",
            en_mo(total_apres),
            en_mo(POIDS_TOTAL_PREVIENT),
            en_mo(POIDS_TOTAL_REFUSE)
        ));
    }
    if nouveau && !dossier.is_empty() && etat.dossiers >= DOSSIERS_PREVIENT {
        alertes.push(format!(
            "{} dossiers de fichiers confiés (au-delà de {DOSSIERS_PREVIENT}). Le refus \
             est à {DOSSIERS_REFUSE}.",
            etat.dossiers + 1
        ));
    }
    if nouveau && entrees_ici >= ENTREES_PREVIENT {
        alertes.push(format!(
            "ce dossier atteint {} entrées (au-delà de {ENTREES_PREVIENT}). Le refus est \
             à {ENTREES_REFUSE} — ranger un lot dans un sous-dossier le ramène à une.",
            entrees_ici + 1
        ));
    }

    if alertes.is_empty() {
        Ok(Verdict::Passe)
    } else {
        Ok(Verdict::Previent { alertes })
    }
}

/// Contrôle **et** consigne : ce qui prévient laisse une trace, ce qui refuse
/// lève une erreur.
///
/// La trace est une `anomalie` (par projet, comme tout ce qui concerne les
/// données d'un projet depuis S10) : prévenir dans un retour que personne ne
/// relit, ce serait ne pas prévenir.
pub async fn exiger(db: &Db, projet_id: i64, chemin: &str, taille: i64) -> AppResult<Verdict> {
    let verdict = verifier(db, projet_id, chemin, taille).await?;
    match &verdict {
        Verdict::Refuse { parce_que } => Err(anyhow::anyhow!("{parce_que}").into()),
        Verdict::Previent { alertes } => {
            for alerte in alertes {
                crate::anomalie::signaler(db, projet_id, QUOTA_APPROCHE, chemin, alerte).await?;
            }
            Ok(verdict)
        }
        Verdict::Passe => Ok(verdict),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_lot_range_compte_pour_une_entree() {
        // Quarante maquettes dans un dossier : **une** entrée à la racine.
        let chemins: Vec<String> = (0..40)
            .map(|i| format!(".solo/assets/lot-maquettes/m{i}.png"))
            .collect();
        assert_eq!(entrees_racine(&chemins), 1);

        // Les mêmes quarante posées en vrac : quarante entrées.
        let vrac: Vec<String> = (0..40).map(|i| format!(".solo/assets/m{i}.png")).collect();
        assert_eq!(entrees_racine(&vrac), 40);
    }

    #[test]
    fn le_dossier_se_lit_sous_la_racine_du_contrat() {
        assert_eq!(dossier_de(".solo/assets/lot/a.png"), "lot");
        assert_eq!(dossier_de(".solo/assets/a.png"), "");
    }

    #[test]
    fn les_seuils_sont_croissants_et_de_deux_natures() {
        assert!(DOSSIERS_PREVIENT < DOSSIERS_REFUSE);
        assert!(ENTREES_PREVIENT < ENTREES_REFUSE);
        assert!(POIDS_FICHIER_PREVIENT < POIDS_FICHIER_REFUSE);
        assert!(POIDS_TOTAL_PREVIENT < POIDS_TOTAL_REFUSE);
        // Deux natures : un quota de poids ne borne aucun rangement, et
        // réciproquement.
        assert!(POIDS_FICHIER_REFUSE > ENTREES_REFUSE);
    }
}
