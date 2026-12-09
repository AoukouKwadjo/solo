//! D'où vient un élément — tâche d'idéation `archi-id-provenance`.
//!
//! « Faire de la source, du repère d'origine et de la date d'entrée des
//! attributs **ordinaires** de l'élément. Le chemin de fichier survit ainsi
//! comme information utile, sans plus porter aucune identité. »
//!
//! Depuis `archi-id-interne`, l'identité d'un élément est son `uid`. La
//! provenance est donc libre de n'être qu'une **information** : on peut la
//! corriger, l'enrichir, la voir changer quand un élément revient par un autre
//! canal — rien de tout cela ne fait de lui un autre élément.
//!
//! ## L'avertissement de l'idéation, et ce qu'il impose ici
//!
//! > ⚠️ Le repère d'origine doit rester **opaque et propre à chaque source** —
//! > jamais un chemin de fichier déguisé. Une saisie, une ligne de tableur ou
//! > une entrée faite dans un navigateur n'ont pas de chemin ; exiger un
//! > emplacement de type système réintroduirait par la fenêtre la béquille
//! > qu'on retire par la porte.
//!
//! Trois conséquences, toutes vérifiables :
//!
//! 1. **le repère est facultatif** — une saisie n'en a aucun ;
//! 2. **le cœur ne l'interprète jamais** — aucune fonction ici ne le découpe,
//!    ne le normalise ni n'en déduit quoi que ce soit. Seul l'adaptateur qui
//!    l'a écrit sait le relire ;
//! 3. **le vocabulaire des sources est ouvert** — ajouter un canal ne demande
//!    aucune migration. La table `ingestion` porte encore un `CHECK` fermé, et
//!    c'est précisément ce qui avait forcé le canal « fichier » à s'écrire
//!    `claude_mcp` : une valeur fausse, faute de place pour la vraie.

use serde::{Deserialize, Serialize};

/// Canal d'entrée d'un élément. Ces constantes sont des **repères de lecture**,
/// pas une énumération fermée : n'importe quelle chaîne est acceptée par le
/// magasin, sans quoi la prochaine source inventée devrait mentir sur son nom.
pub const FICHIER: &str = "fichier";
pub const SAISIE: &str = "saisie";
pub const MCP: &str = "mcp";
pub const SCAN: &str = "scan";
/// Lignes déjà présentes avant que la provenance ne soit un concept.
pub const INCONNUE: &str = "inconnue";

/// D'où vient un élément. Attribut ordinaire : contrairement à `uid`, il peut
/// changer sans que l'élément devienne un autre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    /// Le canal d'entrée (`fichier`, `saisie`, `mcp`, …).
    pub source: String,
    /// Repère **opaque**, dont le sens appartient à la source. `None` est un cas
    /// normal, pas une donnée manquante : une saisie n'a rien à repérer.
    pub repere: Option<String>,
}

impl Provenance {
    /// Provenance d'un fichier. Le chemin relatif sert de repère — utile à
    /// relire, sans plus aucun rôle d'identité.
    pub fn fichier(repere: impl Into<String>) -> Self {
        Self {
            source: FICHIER.into(),
            repere: Some(repere.into()),
        }
    }

    /// Provenance d'une saisie directe : aucun repère, et c'est très bien.
    pub fn saisie() -> Self {
        Self {
            source: SAISIE.into(),
            repere: None,
        }
    }

    /// Provenance quelconque — le point d'entrée des sources que Solo ne
    /// connaît pas encore.
    pub fn depuis(source: impl Into<String>, repere: Option<String>) -> Self {
        Self {
            source: source.into(),
            repere,
        }
    }
}

impl Default for Provenance {
    fn default() -> Self {
        Self {
            source: INCONNUE.into(),
            repere: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_saisie_n_a_pas_de_repere() {
        assert_eq!(Provenance::saisie().repere, None);
    }

    #[test]
    fn le_repere_traverse_sans_etre_touche() {
        // Ni chemin, ni forme imposée : le cœur ne doit rien en faire.
        for brut in ["ligne 42", "urn:tableur:B7", "", "  espaces  "] {
            let p = Provenance::depuis("tableur", Some(brut.into()));
            assert_eq!(p.repere.as_deref(), Some(brut));
        }
    }

    #[test]
    fn une_source_inedite_est_acceptee_telle_quelle() {
        // Le jour où Solo lira des courriels, ça ne doit pas demander de migration.
        let p = Provenance::depuis("courriel", None);
        assert_eq!(p.source, "courriel");
    }
}
