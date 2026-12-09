//! Les trois classes d'opération — tâche d'idéation `archi-classe-operation`.
//!
//! « Regrouper les opérations en trois classes — **immédiat, court, long** —
//! chacune portant un seuil **fixe, déclaré, jamais recalculé depuis la
//! mesure**. Chaque verbe et chaque recette déclare sa classe ; sans classe,
//! refus au registre. Le seuil décide du **régime avant d'exécuter** : au-delà
//! de la classe longue, l'opération part en file au lieu de bloquer l'écran. »
//!
//! ## Pourquoi les seuils ne se mesurent pas
//!
//! C'est le piège que l'idéation désamorce explicitement. Un seuil dérivé de la
//! mesure s'adapte à la dégradation : l'outil devient lent, le seuil monte, et
//! plus rien ne dépasse jamais. Une lenteur qui se normalise est une lenteur que
//! personne ne peut plus signaler.
//!
//! Les seuils sont donc des **constantes déclarées**. La détection d'une
//! dégradation est un autre sujet (`archi-observations-perf`), qui compare une
//! exécution à **son propre historique**, jamais au seuil.
//!
//! ## Le seuil décide avant, pas après
//!
//! Une opération déclarée **longue** ne bloque pas l'écran en attendant de
//! s'avérer longue : elle part en file **parce qu'elle est déclarée ainsi**. La
//! décision est prise sur la déclaration, donc sans rien exécuter — c'est la
//! même discipline que partout ailleurs dans cette couche.

use serde::Serialize;

/// Une classe d'opération et son seuil.
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct Classe {
    pub code: &'static str,
    /// Le seuil, en millisecondes. **Fixe** : jamais recalculé depuis la mesure.
    pub seuil_ms: u64,
    pub description: &'static str,
}

/// Régime d'exécution décidé par la classe, **avant** d'exécuter.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Regime {
    /// Se déroule tout de suite : l'appelant attend.
    Direct,
    /// Part en file : l'écran reste rendu.
    File,
}

/// **Les trois classes.** Vocabulaire fermé, seuils constants.
pub const CLASSES: &[Classe] = &[
    Classe {
        code: "immediat",
        seuil_ms: 100,
        description: "Se termine dans le temps d'un clic. Rien à annoncer.",
    },
    Classe {
        code: "court",
        seuil_ms: 2_000,
        description: "Quelques secondes : on attend, mais on le montre.",
    },
    Classe {
        code: "long",
        seuil_ms: 30_000,
        description: "Assez long pour qu'attendre soit une faute : part en file.",
    },
];

/// La classe portant ce code.
pub fn classe(code: &str) -> Option<&'static Classe> {
    CLASSES.iter().find(|c| c.code == code.trim())
}

/// Le régime d'une classe — décidé **avant** l'exécution.
pub fn regime(code: &str) -> Regime {
    match code.trim() {
        "long" => Regime::File,
        _ => Regime::Direct,
    }
}

/// **Le refus.** Une déclaration sans classe, ou avec une classe inconnue, n'entre pas.
///
/// Sans elle, l'opération n'aurait pas de régime : elle s'exécuterait en
/// bloquant, et personne ne saurait dire si c'est normal.
pub fn exiger(code: &str) -> crate::error::AppResult<&'static Classe> {
    let code = code.trim();
    if code.is_empty() {
        return Err(anyhow::anyhow!(
            "classe d'opération manquante. Chaque recette déclare la sienne : {}. \
             Sans classe, rien ne peut décider si l'opération doit bloquer l'écran \
             ou partir en file.",
            liste()
        )
        .into());
    }
    classe(code).ok_or_else(|| {
        anyhow::anyhow!(
            "classe d'opération inconnue : « {code} ». Les trois classes sont {}. \
             Elles ne s'étendent pas : trois régimes suffisent, et un quatrième \
             demanderait de dire ce qu'il change.",
            liste()
        )
        .into()
    })
}

fn liste() -> String {
    CLASSES
        .iter()
        .map(|c| format!("{} (≤ {} ms)", c.code, c.seuil_ms))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_seuils_sont_croissants_et_distincts() {
        let mut precedent = 0;
        for c in CLASSES {
            assert!(
                c.seuil_ms > precedent,
                "les seuils doivent croître : {} après {precedent}",
                c.seuil_ms
            );
            precedent = c.seuil_ms;
        }
        assert_eq!(CLASSES.len(), 3);
    }

    #[test]
    fn seule_la_classe_longue_part_en_file() {
        assert_eq!(regime("immediat"), Regime::Direct);
        assert_eq!(regime("court"), Regime::Direct);
        assert_eq!(regime("long"), Regime::File);
    }

    #[test]
    fn sans_classe_le_refus_dit_pourquoi() {
        let erreur = exiger("").unwrap_err().to_string();
        assert!(erreur.contains("bloquer l'écran"), "{erreur}");
        let erreur = exiger("eternel").unwrap_err().to_string();
        assert!(erreur.contains("eternel") && erreur.contains("immediat"));
    }
}
