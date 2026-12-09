//! Le registre **fermé** des verbes — tâche d'idéation `archi-registre-verbes`.
//!
//! « Fixer les primitives exécutables en vocabulaire fini, étendu seulement par
//! du code relu. Une déclaration compose des verbes, elle n'en invente jamais.
//! Sans cette frontière, une proposition ou une recette devient une **exécution
//! de code arbitraire déguisée en donnée**. »
//!
//! ## Pourquoi ce vocabulaire-ci n'est PAS dans le registre
//!
//! Depuis `archi-registre-modules`, la règle du projet est claire : ce qui est
//! une liste devient de la donnée, et l'ajouter ne recompile rien. Collections,
//! modules, axes d'exploration, concepts, genres de fournisseurs — tous en base.
//!
//! **Les verbes sont l'exception, et la seule.** La table `registre_entree`
//! s'écrit à chaud par une commande de l'agent (`definir_entree_registre`). Y
//! mettre les verbes reviendrait à offrir un chemin de données vers l'exécution :
//! qui peut écrire une ligne pourrait inventer une primitive. C'est exactement la
//! bascule que cette tâche existe pour empêcher.
//!
//! D'où un tableau `const` en Rust : **étendu seulement par du code relu**, donc
//! par une compilation, donc par une revue et un commit signé.
//!
//! ## Global, mais pas partout disponible
//!
//! Un seul vocabulaire, partout — sinon il se fragmenterait en dialectes. Ce qui
//! varie, c'est la **disponibilité** : lancer une commande n'existe pas dans un
//! navigateur, ni sur une montre. Chaque verbe déclare donc la **capacité** qu'il
//! exige, et c'est l'annonce de capacités du déploiement (`archi-capacites`) qui
//! tranche — pas un registre par plateforme.
//!
//! Le cœur nomme la capacité ; il ne sait pas si elle est présente. C'est la
//! séparation qui lui permettra un jour de compiler pour le navigateur.

use serde::Serialize;

/// Capacités nommées par les verbes. Ce sont des **noms**, pas des permissions :
/// le cœur ne sait pas ce que ce déploiement-ci sait faire, et n'a pas à le
/// savoir.
pub const RUNNER: &str = "runner";
pub const COFFRE: &str = "coffre";
pub const DISQUE: &str = "disque";

/// Une primitive exécutable.
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct Verbe {
    pub code: &'static str,
    pub libelle: &'static str,
    pub description: &'static str,
    /// La capacité exigée du déploiement. `None` = aucune, donc disponible
    /// partout, y compris dans un navigateur.
    pub capacite: Option<&'static str>,
    /// La classe d'opération (`archi-classe-operation`). Champ **obligatoire**
    /// du tableau `const` : un verbe sans classe ne compile pas — la garantie la
    /// plus forte que « sans classe, refus au registre » puisse prendre.
    pub classe: &'static str,
    /// Effet qu'on ne peut pas défaire : à confirmer avant d'agir
    /// (`.claude/rules/security.md` §6). C'est une **propriété déclarée**, pas
    /// une politique — ce qu'on en fait appartient à celui qui exécute.
    pub irreversible: bool,
}

/// **Le vocabulaire complet.** S'allonge par une compilation, jamais par une
/// écriture en base.
///
/// Chaque entrée correspond à quelque chose que Solo sait déjà faire : ce
/// registre décrit l'existant, il ne promet rien. Un verbe qui n'aurait aucune
/// mise en œuvre serait une déclaration acceptée qui échouerait à l'exécution —
/// précisément la surprise que la couche décision cherche à supprimer.
pub const TOUS: &[Verbe] = &[
    Verbe {
        code: "noter-valeur",
        libelle: "Noter une valeur",
        description: "Écrire ce qu'on vient d'apprendre dans la mémoire du projet.",
        capacite: None,
        classe: "immediat",
        irreversible: false,
    },
    Verbe {
        code: "ingerer-element",
        libelle: "Faire entrer un élément",
        description: "Faire entrer une connaissance par le contrat d'entrée commun.",
        capacite: None,
        classe: "immediat",
        irreversible: false,
    },
    Verbe {
        code: "ingerer-projet",
        libelle: "Ingérer le dossier .solo/",
        description: "Relire tout le dossier de connaissance d'un projet.",
        capacite: Some(DISQUE),
        classe: "court",
        irreversible: false,
    },
    Verbe {
        code: "lancer-commande",
        libelle: "Lancer une commande",
        description: "Exécuter une commande sur la machine et en attendre la sortie.",
        capacite: Some(RUNNER),
        classe: "court",
        irreversible: true,
    },
    Verbe {
        code: "lancer-detache",
        libelle: "Lancer sans attendre",
        description: "Démarrer un programme et rendre la main immédiatement.",
        capacite: Some(RUNNER),
        classe: "immediat",
        irreversible: true,
    },
    Verbe {
        code: "ouvrir-chemin",
        libelle: "Ouvrir un chemin",
        description: "Ouvrir un dossier ou une adresse avec l'application du système.",
        capacite: Some(RUNNER),
        classe: "immediat",
        irreversible: false,
    },
    Verbe {
        code: "creer-dossier",
        libelle: "Créer un dossier",
        description: "Créer un dossier et ses parents sur le disque.",
        capacite: Some(RUNNER),
        classe: "immediat",
        irreversible: true,
    },
    Verbe {
        code: "lire-secret",
        libelle: "Lire un secret",
        description: "Déchiffrer un identifiant du coffre-fort pour l'utiliser.",
        capacite: Some(COFFRE),
        classe: "immediat",
        irreversible: false,
    },
];

/// Le verbe portant ce code, `None` s'il n'existe pas.
pub fn obtenir(code: &str) -> Option<&'static Verbe> {
    let code = code.trim();
    TOUS.iter().find(|v| v.code == code)
}

/// Tous les verbes — la liste est publique, c'est ce qui la rend vérifiable.
pub fn tous() -> &'static [Verbe] {
    TOUS
}

/// **Le refus.** Une déclaration qui nomme un verbe inconnu n'est pas écrite.
///
/// Même forme que le refus des concepts (`archi-concept-vocabulaire`) : tous les
/// inconnus d'un coup, et le vocabulaire disponible proposé. Ici, le message dit
/// en plus **pourquoi** on ne peut pas simplement en ajouter un — sans cette
/// phrase, le refus passe pour une lourdeur administrative.
pub fn exiger(codes: &[&str]) -> crate::error::AppResult<()> {
    let mut inconnus: Vec<&str> = codes
        .iter()
        .map(|c| c.trim())
        .filter(|c| obtenir(c).is_none())
        .collect();
    inconnus.sort_unstable();
    inconnus.dedup();
    if inconnus.is_empty() {
        return Ok(());
    }

    let connus: Vec<&str> = TOUS.iter().map(|v| v.code).collect();
    Err(anyhow::anyhow!(
        "verbe(s) inconnu(s) : {}. Une déclaration compose des verbes, elle n'en invente \
         jamais — sans quoi elle deviendrait de l'exécution de code arbitraire déguisée en \
         donnée. Verbes disponibles : {}. En ajouter un demande une modification du cœur, \
         relue et compilée.",
        inconnus.join(", "),
        connus.join(", ")
    )
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_codes_sont_uniques_et_bien_formes() {
        let mut vus = std::collections::HashSet::new();
        for v in TOUS {
            assert!(vus.insert(v.code), "verbe dupliqué : {}", v.code);
            assert!(
                crate::concept::forme_code_valide(v.code),
                "« {} » ne suit pas la forme des codes",
                v.code
            );
            assert!(!v.libelle.is_empty() && !v.description.is_empty());
        }
    }

    #[test]
    fn les_capacites_nommees_sont_celles_qui_existent() {
        // Un verbe qui exigerait une capacité que personne n'annonce serait
        // indisponible partout, en silence.
        for v in TOUS {
            if let Some(c) = v.capacite {
                assert!(
                    [RUNNER, COFFRE, DISQUE].contains(&c),
                    "capacité inconnue « {c} » pour le verbe {}",
                    v.code
                );
            }
        }
    }

    #[test]
    fn un_verbe_invente_est_refuse_avec_la_raison() {
        let erreur = exiger(&["noter-valeur", "rm-rf"]).unwrap_err().to_string();
        assert!(erreur.contains("rm-rf"));
        assert!(!erreur.starts_with("verbe(s) inconnu(s) : noter-valeur"));
        assert!(erreur.contains("code arbitraire"), "le refus doit dire pourquoi");
        assert!(exiger(&["noter-valeur"]).is_ok());
    }

    #[test]
    fn ce_qui_ne_se_defait_pas_est_declare_comme_tel() {
        assert!(obtenir("lancer-commande").unwrap().irreversible);
        assert!(!obtenir("noter-valeur").unwrap().irreversible);
    }
}
