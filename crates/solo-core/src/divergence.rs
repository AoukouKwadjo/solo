//! Un conflit devient une question posée — `archi-sync-conflit-question`.
//!
//! « **Renoncer à écrire une machinerie de résolution** qui ne s'exécuterait
//! presque jamais, et donc ne serait jamais éprouvée. Présenter la divergence et
//! laisser l'utilisateur trancher — **il apprend au passage que deux appareils
//! ont divergé.** »
//!
//! ## Le renoncement est le contenu de la tâche
//!
//! Une fusion automatique de deux magasins divergents est du code qui tournerait
//! trois fois par an. Il serait écrit une fois, jamais relu, jamais éprouvé, et
//! se tromperait au pire moment — celui où quelqu'un compte sur lui pour ne pas
//! perdre son travail. Moins élégant et strictement plus fiable : **signaler et
//! demander**.
//!
//! Ce module ne contient donc **aucune règle de fusion**, et un test le vérifie
//! en lisant sa source. Ce qu'il contient : de quoi poser la question au bon
//! endroit, et de quoi ranger la réponse.
//!
//! ## Aucune machinerie neuve non plus
//!
//! La question passe par les **sollicitations** (S20/S21), donc :
//!
//! - elle survit à la fermeture de l'app — une divergence découverte le soir se
//!   retrouve le lendemain ;
//! - elle est **regroupable, reportable**, et passe par le **budget
//!   d'interruptions** (S40) comme n'importe quelle autre demande. Une divergence
//!   n'est pas une urgence : rien n'est perdu, les deux versions existent ;
//! - l'index unique de S20 fait qu'il n'y a **qu'une question de divergence
//!   ouverte par projet**. Sans lui, chaque tentative de synchronisation en
//!   empilerait une de plus.
//!
//! ## Ce que la question enseigne
//!
//! « Il apprend au passage que deux appareils ont divergé » : le libellé nomme
//! les deux magasins, dit **combien d'écritures** chacun a que l'autre ignore, et
//! dit ce que choisir entraîne. Une question qui demanderait « A ou B ? » sans
//! rien expliquer ferait perdre exactement l'information que la divergence
//! apportait.

use serde::Serialize;

use crate::db::Db;
use crate::error::AppResult;
use crate::horloge::{Relation, Verdict};
use crate::sollicitation::{self, NouvelleSollicitation, Sollicitation};

/// Le concept sous lequel la décision est rangée. Déclaré dans le socle
/// embarqué (S23) : le vocabulaire dont l'outil a besoin pour lui-même se
/// déclare comme le reste.
pub const CONCEPT: &str = "magasin-retenu";

/// Ce qu'une divergence a produit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Posee {
    pub sollicitation: Sollicitation,
    /// Les magasins entre lesquels il faut choisir, dans l'ordre du libellé.
    pub choix: Vec<String>,
}

/// Rédige la question. Volontairement factuelle : Solo constate, il ne
/// recommande pas — recommander reviendrait à trancher en s'en défendant.
fn libelle(moi: &str, autre: &str, verdict: &Verdict) -> String {
    let ici: i64 = verdict.manque_la_bas.iter().map(|m| m.chez_l_autre - m.connu).sum();
    let la_bas: i64 = verdict.manque_ici.iter().map(|m| m.chez_l_autre - m.connu).sum();
    format!(
        "Deux appareils ont divergé : chacun a écrit sans voir l'autre. « {moi} » a \
         {ici} écriture(s) que « {autre} » ignore ; « {autre} » en a {la_bas} que \
         « {moi} » ignore. Rien n'est perdu — les deux versions existent. Choisis \
         celui qui fait foi : son journal sera rejoué vers l'autre, et ce que l'autre \
         avait écrit de son côté restera dans son propre journal."
    )
}

/// **Pose la question si — et seulement si — il y a divergence.**
///
/// Les trois autres relations n'ont rien à demander : elles se règlent par un
/// rejeu (S42), qui n'exige aucune décision humaine. Interrompre quelqu'un pour
/// lui annoncer que tout va bien est la meilleure façon de lui apprendre à
/// ignorer les questions.
pub async fn poser(
    db: &Db,
    projet_id: i64,
    moi: &str,
    autre: &str,
    verdict: &Verdict,
) -> AppResult<Option<Posee>> {
    if verdict.relation != Relation::Divergentes {
        return Ok(None);
    }
    let demande = sollicitation::poser(
        db,
        projet_id,
        &NouvelleSollicitation {
            concept: CONCEPT.into(),
            libelle: Some(libelle(moi, autre, verdict)),
            // Une **question**, jamais une proposition : proposer une valeur
            // pré-remplie reviendrait à dire qu'on sait laquelle est la bonne.
            proposee: None,
            recette: None,
            groupe: None,
            // Reportable : rien n'est perdu, les deux versions existent.
            reportable: true,
            // Le choix se défait — l'autre journal reste entier de son côté.
            reversible: true,
            // Un **choix** entre deux magasins nommés : depuis S52, la question
            // peut le dire, et une réponse hors liste est refusée.
            format: "choix".into(),
            options: format!("{moi}|{autre}"),
        },
    )
    .await?;

    Ok(Some(Posee {
        sollicitation: demande,
        choix: vec![moi.to_string(), autre.to_string()],
    }))
}

/// Ce que la décision humaine entraîne — **dite, pas exécutée**.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Tranchee {
    /// Le magasin qui fait foi.
    pub retenu: String,
    /// Ce qu'il reste à faire, en clair. Ce module n'agit pas : rejouer est le
    /// travail de `journal::rejouer`, et il demande les deux magasins.
    pub prochaine_action: String,
}

/// **Range la décision** et dit ce qu'elle entraîne.
///
/// Passe par `sollicitation::repondre`, donc la réponse est écrite en mémoire
/// sous [`CONCEPT`] : la prochaine divergence saura ce qui avait été choisi la
/// dernière fois, sans que personne ait à s'en souvenir.
pub async fn trancher(db: &Db, sollicitation_id: i64, retenu: &str) -> AppResult<Tranchee> {
    let retenu = retenu.trim();
    if retenu.is_empty() {
        return Err(anyhow::anyhow!(
            "aucun magasin retenu : une divergence se tranche en nommant celui qui fait foi."
        )
        .into());
    }
    sollicitation::repondre(db, sollicitation_id, retenu).await?;
    Ok(Tranchee {
        retenu: retenu.to_string(),
        prochaine_action: format!(
            "rejouer le journal de « {retenu} » vers l'autre magasin. Ce que l'autre avait \
             écrit de son côté n'est pas effacé : son journal le garde, et il reste \
             rejouable dans l'autre sens."
        ),
    })
}

/// Les divergences en attente d'une décision, pour un projet.
pub async fn en_attente(db: &Db, projet_id: i64) -> AppResult<Vec<Sollicitation>> {
    let ouvertes = sollicitation::lister(db, projet_id, Some(sollicitation::OUVERTE)).await?;
    Ok(ouvertes.into_iter().filter(|s| s.concept == CONCEPT).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::horloge::Manque;

    fn verdict_divergent() -> Verdict {
        Verdict {
            relation: Relation::Divergentes,
            manque_ici: vec![Manque {
                magasin: "B".into(),
                connu: 1,
                chez_l_autre: 4,
            }],
            manque_la_bas: vec![Manque {
                magasin: "A".into(),
                connu: 3,
                chez_l_autre: 5,
            }],
            parce_que: String::new(),
        }
    }

    #[test]
    fn la_question_enseigne_ce_qui_s_est_passe() {
        let texte = libelle("A", "B", &verdict_divergent());
        assert!(texte.contains("Deux appareils ont divergé"));
        assert!(texte.contains("a 2 écriture(s)"), "{texte}"); // 5 − 3, côté A
        assert!(texte.contains("en a 3 que"), "{texte}"); // 4 − 1, côté B
        assert!(texte.contains("Rien n'est perdu"), "{texte}");
    }

    #[test]
    fn la_question_ne_recommande_rien() {
        let texte = libelle("A", "B", &verdict_divergent()).to_lowercase();
        for recommandation in [
            "nous recommandons",
            "il vaut mieux",
            "de préférence",
            "conseillé",
            "probablement",
        ] {
            assert!(
                !texte.contains(recommandation),
                "« {recommandation} » reviendrait à trancher en s'en défendant"
            );
        }
    }
}
