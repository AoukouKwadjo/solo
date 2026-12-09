//! Mesure d'usage, de fiabilité et de coût réel — tâche `archi-mesure-fiabilite`.
//!
//! « Compter, pour chaque déclaration, ses exécutions, ses aboutissements, ses
//! échecs et son coût constaté. Choisir entre deux fournisseurs redevient la
//! comparaison de **deux nombres mesurés**, ce qui corrige silencieusement les
//! coûts supposés écrits à la main. »
//!
//! ## Le cœur ne regarde pas l'horloge
//!
//! Mesurer suppose une horloge, et une horloge est **située** (S37,
//! `archi-coeur-portable`). Ce module ne l'appelle donc jamais : la durée lui
//! est **apportée** par celui qui a exécuté — l'agent. C'est la coupure que
//! l'idéation annonce pour les adaptateurs, appliquée à la mesure : *prendre le
//! temps est situé, en tirer une conclusion est portable*.
//!
//! ## Ce que la mesure corrige, et ce qu'elle ne corrigera jamais
//!
//! | | corrigé par la mesure ? | pourquoi |
//! |---|---|---|
//! | **coût machine** | oui | c'est du temps, et le temps se chronomètre |
//! | **coût d'attention** | **non, jamais** | une durée ne dit rien de ce qu'une interruption coûte à quelqu'un |
//!
//! La seconde ligne est la garde de tout ce module. Mesurer une durée puis la
//! présenter comme un coût d'attention referait, par la porte de derrière,
//! l'erreur que `archi-cout-attention` a corrigée en S19 : traiter la personne
//! comme une ressource dont le prix est un nombre de millisecondes. Un test
//! vérifie qu'aucune correction ne touche `cout_attention`.
//!
//! ## Le coût constaté se compte **par aboutissement**
//!
//! Pas par tentative. Une voie qui échoue une fois sur deux a coûté du temps et
//! n'a rien livré : ce temps-là compte, et il compte contre elle. Cette seule
//! règle rend inutile toute pénalité ad hoc pour l'infidélité —
//!
//! ```text
//! coût constaté = durée totale / aboutissements
//! ```
//!
//! …et une voie qui n'aboutit jamais est au maximum de l'échelle, sans être
//! disqualifiée pour autant : le moteur informe, il n'interdit pas (S28).
//!
//! ## Combien d'observations avant de croire la mesure
//!
//! [`OBSERVATIONS_MIN`] est une **constante du binaire**, pas un réglage dérivé
//! de la mesure — c'est la règle de `archi-classe-operation` (S34), et elle vaut
//! ici plus qu'ailleurs : un seuil de confiance calculé sur les données qu'il
//! sert à filtrer finit par se croire lui-même. En dessous, **la déclaration
//! tient** : trois exécutions ne réfutent pas une supposition.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;
use crate::fournisseur::Fournisseur;

/// Genre mesuré : une recette qu'on déroule.
pub const RECETTE: &str = "recette";
/// Genre mesuré : une voie d'obtention.
pub const FOURNISSEUR: &str = "fournisseur";

/// Les deux genres, et rien d'autre : ce sont les deux seules déclarations
/// qu'on *exécute*. Un concept ne s'exécute pas, un verbe n'existe pas seul.
pub const GENRES: &[&str] = &[RECETTE, FOURNISSEUR];

/// Nombre d'aboutissements en dessous duquel la mesure ne remplace rien.
///
/// **Constante déclarée, jamais recalculée** (`archi-classe-operation`). Cinq :
/// assez pour qu'un coup de chance ne renverse pas un classement, assez peu pour
/// qu'une voie réellement utilisée soit corrigée dans la journée.
pub const OBSERVATIONS_MIN: i64 = 5;

/// Ce qu'une exécution a donné. Deux issues, parce qu'il n'y en a pas de
/// troisième : ou la chose a livré, ou elle n'a pas livré.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Issue {
    Abouti,
    Echoue,
}

/// Les compteurs d'une déclaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromRow)]
pub struct Mesure {
    pub id: i64,
    pub uid: String,
    pub genre: String,
    pub sujet: String,
    pub executions: i64,
    pub aboutissements: i64,
    pub echecs: i64,
    pub duree_totale_ms: i64,
    /// La durée de **la dernière** exécution (migration 0026). Une seule valeur,
    /// pas un historique : c'est ce qui permet de répondre à « est-ce que ça
    /// vient de déraper ? » sans écrire une ligne par exécution.
    pub derniere_duree_ms: i64,
    pub premier_le: String,
    pub dernier_le: String,
}

impl Mesure {
    /// Part des exécutions qui ont livré. `None` tant que rien n'a été exécuté —
    /// et surtout pas `1.0`, qui ferait passer l'ignorance pour la perfection.
    pub fn fiabilite(&self) -> Option<f64> {
        if self.executions == 0 {
            return None;
        }
        Some(self.aboutissements as f64 / self.executions as f64)
    }

    /// **Le coût constaté**, en millisecondes **par aboutissement**.
    ///
    /// `None` quand il n'y a rien à diviser — ni parce que rien n'a tourné, ni
    /// parce que **rien n'a abouti** : du temps dépensé sans jamais livrer n'a
    /// pas de coût *par résultat*, et rendre la durée totale à la place ferait
    /// passer six échecs rapides pour une voie économique. Le cas est traité
    /// pour ce qu'il est par [`Mesure::cout_sur_echelle`].
    pub fn cout_constate_ms(&self) -> Option<i64> {
        if self.executions == 0 || self.aboutissements == 0 {
            return None;
        }
        Some(self.duree_totale_ms / self.aboutissements)
    }

    /// Le coût constaté ramené sur l'échelle 0..3 des déclarations.
    ///
    /// Une voie qui **n'aboutit jamais** est au maximum de l'échelle — et pas
    /// exclue : le moteur informe, il n'interdit pas (S28). Elle reste
    /// sollicitable, en dernier.
    pub fn cout_sur_echelle(&self) -> Option<i64> {
        if self.executions == 0 {
            return None;
        }
        match self.cout_constate_ms() {
            Some(ms) => Some(cout_sur_echelle(ms)),
            None => Some(crate::fournisseur::COUT_MAX),
        }
    }

    /// La mesure est-elle assez fournie pour valoir mieux qu'une supposition ?
    pub fn concluante(&self) -> bool {
        self.executions >= OBSERVATIONS_MIN
    }

    /// **La dernière exécution a-t-elle nettement dérapé ?** — comparaison à
    /// *son propre passé*, jamais à un seuil (`archi-classe-operation`).
    ///
    /// Deux garde-fous, tous deux nécessaires : il faut assez d'historique pour
    /// qu'« habituellement » veuille dire quelque chose, et il faut un plancher
    /// absolu — passer de 2 ms à 8 ms est un facteur 4 qui ne dérange personne.
    pub fn derive_de(&self, facteur: i64, plancher_ms: i64) -> Option<i64> {
        if !self.concluante() {
            return None;
        }
        let habitude = self.cout_constate_ms()?;
        if self.derniere_duree_ms < plancher_ms {
            return None;
        }
        (self.derniere_duree_ms >= habitude.max(1) * facteur).then_some(habitude)
    }
}

/// Traduit un coût constaté sur l'échelle 0..3 des déclarations, en réutilisant
/// les **seuils fixes** des classes d'opération (S34).
///
/// Un point compte : la mesure **ne rend jamais une voie gratuite**. Le zéro de
/// l'échelle veut dire « ne coûte rien », et l'avoir chronométrée prouve le
/// contraire. Le plancher mesuré est donc 1.
pub fn cout_sur_echelle(cout_ms: i64) -> i64 {
    let seuil = |code: &str| {
        crate::operation::classe(code)
            .map(|c| c.seuil_ms as i64)
            .unwrap_or(i64::MAX)
    };
    if cout_ms <= seuil("immediat") {
        1
    } else if cout_ms <= seuil("court") {
        2
    } else {
        3
    }
}

/// **Enregistre une exécution.** Un `UPDATE` sur une ligne, jamais un `INSERT`
/// par exécution : voir l'en-tête de la migration.
///
/// `duree_ms` vient de l'appelant — le cœur ne consulte pas d'horloge.
pub async fn enregistrer(
    db: &Db,
    genre: &str,
    sujet: &str,
    issue: Issue,
    duree_ms: i64,
) -> AppResult<Mesure> {
    let genre = genre.trim();
    if !GENRES.contains(&genre) {
        return Err(anyhow::anyhow!(
            "genre mesurable inconnu : « {genre} ». Seuls {} s'exécutent, donc seuls \
             eux se mesurent.",
            GENRES.join(" et ")
        )
        .into());
    }
    let sujet = sujet.trim();
    if sujet.is_empty() {
        return Err(anyhow::anyhow!("une mesure sans sujet ne mesure rien").into());
    }
    // Une durée négative est un bug d'horloge chez l'appelant, pas une donnée :
    // on la ramène à zéro plutôt que de laisser le CHECK refuser l'écriture et
    // faire échouer une exécution qui, elle, avait réussi.
    let duree_ms = duree_ms.max(0);
    let (abouti, echoue) = match issue {
        Issue::Abouti => (1, 0),
        Issue::Echoue => (0, 1),
    };

    sqlx::query(
        "INSERT INTO mesure (uid, genre, sujet, executions, aboutissements, echecs, \
                             duree_totale_ms, derniere_duree_ms) \
         VALUES (?, ?, ?, 1, ?, ?, ?, ?) \
         ON CONFLICT(genre, sujet) DO UPDATE SET \
           executions = executions + 1, \
           aboutissements = aboutissements + excluded.aboutissements, \
           echecs = echecs + excluded.echecs, \
           duree_totale_ms = duree_totale_ms + excluded.duree_totale_ms, \
           derniere_duree_ms = excluded.derniere_duree_ms, \
           dernier_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(genre)
    .bind(sujet)
    .bind(abouti)
    .bind(echoue)
    .bind(duree_ms)
    .bind(duree_ms)
    .execute(db)
    .await?;

    lire(db, genre, sujet)
        .await?
        .ok_or_else(|| anyhow::anyhow!("mesure introuvable après écriture").into())
}

/// Les compteurs d'une déclaration, `None` si elle n'a jamais tourné.
pub async fn lire(db: &Db, genre: &str, sujet: &str) -> AppResult<Option<Mesure>> {
    let m = sqlx::query_as::<_, Mesure>("SELECT * FROM mesure WHERE genre = ? AND sujet = ?")
        .bind(genre.trim())
        .bind(sujet.trim())
        .fetch_optional(db)
        .await?;
    Ok(m)
}

/// Tout ce qui a tourné, le plus récemment utilisé d'abord.
pub async fn lister(db: &Db, genre: Option<&str>) -> AppResult<Vec<Mesure>> {
    let lignes = match genre {
        Some(g) => {
            sqlx::query_as::<_, Mesure>(
                "SELECT * FROM mesure WHERE genre = ? ORDER BY dernier_le DESC, id DESC",
            )
            .bind(g.trim())
            .fetch_all(db)
            .await?
        }
        None => {
            sqlx::query_as::<_, Mesure>("SELECT * FROM mesure ORDER BY dernier_le DESC, id DESC")
                .fetch_all(db)
                .await?
        }
    };
    Ok(lignes)
}

// ── La correction des coûts supposés ────────────────────────────────────────

/// Ce qu'une mesure a corrigé sur une voie — **rendu, jamais caché**.
///
/// « Silencieusement » dans l'idéation veut dire *sans que personne ait à aller
/// réécrire la déclaration*. Ça ne veut pas dire *sans que personne ne le sache* :
/// une décision dont on ne peut pas retrouver la raison n'est plus une décision.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Correction {
    pub fournisseur_uid: String,
    pub concept: String,
    pub genre: String,
    /// Ce que la déclaration disait — **elle n'est pas réécrite**.
    pub cout_declare: i64,
    /// Ce que la mesure dit, sur la même échelle 0..3.
    pub cout_mesure: i64,
    pub executions: i64,
    pub aboutissements: i64,
    /// Millisecondes par aboutissement.
    pub cout_constate_ms: i64,
    pub parce_que: String,
}

/// Les voies d'un concept, **classées sur ce qu'on a mesuré** quand la mesure
/// est concluante, et sur ce qui a été déclaré sinon.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VoiesCorrigees {
    /// Les voies dans l'ordre de sollicitation, coût machine **corrigé en
    /// mémoire**. La ligne en base, elle, garde ce qui a été déclaré.
    pub voies: Vec<Fournisseur>,
    pub corrections: Vec<Correction>,
}

/// Ce qui est réellement mesuré derrière une voie.
///
/// Une voie de genre `recette` délègue à une recette : c'est **la recette** qui
/// s'exécute, donc c'est elle qui se mesure. Conséquence utile — dérouler une
/// recette corrige d'un coup le coût de toutes les voies qui y mènent, sans que
/// personne n'ait rien à déclarer.
fn sujet_mesure(f: &Fournisseur) -> (&'static str, String) {
    match (f.genre.as_str(), f.cible.as_deref()) {
        ("recette", Some(code)) if !code.trim().is_empty() => (RECETTE, code.trim().to_string()),
        _ => (FOURNISSEUR, f.uid.clone()),
    }
}

/// **Le point d'entrée de la tâche** : choisir entre deux voies redevient la
/// comparaison de deux nombres mesurés.
///
/// Ce qui change par rapport à [`crate::fournisseur::pour`] : le `cout_machine`
/// de chaque voie assez éprouvée est remplacé par sa valeur constatée **avant**
/// le classement. Ce qui ne change pas : `cout_attention`, jamais touché, et la
/// ligne en base, jamais réécrite.
pub async fn voies_corrigees(
    db: &Db,
    projet_id: i64,
    concept: &str,
    moment: crate::fournisseur::Moment,
) -> AppResult<VoiesCorrigees> {
    let mut voies = crate::fournisseur::pour(db, projet_id, concept, moment).await?;
    let corrections = corriger(db, &mut voies).await?;
    // Reclasser **après** correction : c'est tout l'objet de la tâche.
    voies.sort_by(|a, b| crate::fournisseur::ordre(moment, a, b));
    Ok(VoiesCorrigees { voies, corrections })
}

/// Applique les coûts constatés à une liste de voies, **en mémoire**.
///
/// Rendue publique parce que d'autres vues (le plan d'une recette, l'écran des
/// voies) doivent pouvoir corriger la même liste sans refaire la requête.
pub async fn corriger(db: &Db, voies: &mut [Fournisseur]) -> AppResult<Vec<Correction>> {
    let mut corrections = Vec::new();
    for voie in voies.iter_mut() {
        let (genre, sujet) = sujet_mesure(voie);
        let Some(mesure) = lire(db, genre, &sujet).await? else {
            continue;
        };
        if !mesure.concluante() {
            continue;
        }
        let Some(mesure_sur_echelle) = mesure.cout_sur_echelle() else {
            continue;
        };
        if mesure_sur_echelle == voie.cout_machine {
            continue;
        }
        // Rien n'a abouti : il n'y a pas de coût *par résultat* à afficher, on
        // rend le temps dépensé en pure perte.
        let cout_ms = mesure.cout_constate_ms().unwrap_or(mesure.duree_totale_ms);
        let fiabilite = mesure.fiabilite().unwrap_or(0.0);
        corrections.push(Correction {
            fournisseur_uid: voie.uid.clone(),
            concept: voie.concept.clone(),
            genre: voie.genre.clone(),
            cout_declare: voie.cout_machine,
            cout_mesure: mesure_sur_echelle,
            executions: mesure.executions,
            aboutissements: mesure.aboutissements,
            cout_constate_ms: cout_ms,
            parce_que: format!(
                "{} exécution(s), {} aboutissement(s) — {} ms par aboutissement, \
                 soit un coût machine de {} au lieu de {} déclaré ({:.0} % de fiabilité)",
                mesure.executions,
                mesure.aboutissements,
                cout_ms,
                mesure_sur_echelle,
                voie.cout_machine,
                fiabilite * 100.0
            ),
        });
        // La correction ne vaut que pour ce classement-ci : la ligne en base
        // garde ce qui a été déclaré, et c'est elle que l'écran montre.
        voie.cout_machine = mesure_sur_echelle;
    }
    Ok(corrections)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesure(executions: i64, aboutissements: i64, duree: i64) -> Mesure {
        Mesure {
            id: 1,
            uid: "u".into(),
            genre: RECETTE.into(),
            sujet: "s".into(),
            executions,
            aboutissements,
            echecs: executions - aboutissements,
            duree_totale_ms: duree,
            derniere_duree_ms: 0,
            premier_le: String::new(),
            dernier_le: String::new(),
        }
    }

    #[test]
    fn rien_de_mesure_ne_vaut_pas_perfection() {
        assert_eq!(mesure(0, 0, 0).fiabilite(), None);
        assert_eq!(mesure(0, 0, 0).cout_constate_ms(), None);
    }

    #[test]
    fn le_cout_se_compte_par_aboutissement_pas_par_tentative() {
        // Dix tentatives, cinq réussites, dix secondes en tout : deux secondes
        // par résultat obtenu, pas une.
        let m = mesure(10, 5, 10_000);
        assert_eq!(m.cout_constate_ms(), Some(2_000));
        assert_eq!(m.fiabilite(), Some(0.5));
    }

    #[test]
    fn une_voie_qui_n_aboutit_jamais_est_au_maximum() {
        // Six échecs **rapides** : la durée totale est courte, et c'est
        // précisément le piège. Il n'y a pas de coût par résultat, donc pas de
        // moyenne flatteuse — la voie est au maximum de l'échelle.
        let m = mesure(6, 0, 900);
        assert_eq!(m.cout_constate_ms(), None);
        assert_eq!(m.cout_sur_echelle(), Some(3));
        assert_eq!(m.fiabilite(), Some(0.0));
    }

    #[test]
    fn la_mesure_ne_rend_jamais_une_voie_gratuite() {
        // Même une exécution instantanée coûte 1 : le zéro appartient à la
        // déclaration, qui seule peut affirmer « ça ne coûte rien ».
        assert_eq!(cout_sur_echelle(0), 1);
        assert_eq!(cout_sur_echelle(99), 1);
        assert_eq!(cout_sur_echelle(1_999), 2);
        assert_eq!(cout_sur_echelle(30_000), 3);
    }
}
