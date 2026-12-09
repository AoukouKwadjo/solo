//! Trouver les personas d'un projet géré, où qu'ils soient déjà.
//!
//! Deux endroits, dans cet ordre :
//!
//! 1. **la connaissance ingérée** — les racines de type `personas`, venues de
//!    `.solo/personas/<corpus>.md` (écrits par `/solo-personas`) ;
//! 2. **le disque du projet**, pour ce qui n'a jamais été ingéré : un
//!    `.solo/personas/` pas encore synchronisé, et les rapports que le skill
//!    `analyse-personas` range dans `reports/` (ou `docs/`). C'est le cas de
//!    tous les projets où les personas ont été construits avant que Solo sache
//!    les montrer — l'onglet doit les trouver sans qu'on relance la collecte.
//!
//! Les deux passent par **la même** lecture (`solo_core::personas::analyser`) :
//! un rapport ne change pas de structure en changeant de dossier.
//!
// SECURITY: lit des fichiers markdown **du dossier du projet**, choisis par le
// nom (`*persona*.md`) dans une liste fixe de sous-dossiers. Aucun chemin n'est
// fourni par l'appelant, donc aucun moyen de lire ailleurs sur la machine. Le
// contenu renvoyé est celui d'un rapport de recherche, pas un secret. La lecture
// du disque est soumise à la capacité `disque` (absente en ligne).

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use solo_core::db::Db;
use solo_core::personas::{analyser, est_rapport_personas, RapportPersonas};
use solo_core::projects::service as projets;

use crate::error::AppResult;

/// Un rapport au-delà de cette taille n'est pas un rapport de personas : on ne
/// le charge pas en mémoire pour le découvrir.
const TAILLE_MAX: u64 = 2 * 1024 * 1024;

/// Les sous-dossiers du projet où l'on cherche un rapport, dans l'ordre.
/// `.solo/personas` : tout markdown y est un corpus, quel que soit son nom.
const DOSSIERS: [(&str, bool); 3] = [(".solo/personas", true), ("reports", false), ("docs", false)];

#[derive(Debug, Serialize)]
pub struct Corpus {
    /// `connaissance` (ingéré) ou `fichier` (trouvé sur le disque, pas ingéré).
    pub origine: &'static str,
    /// Chemin relatif au projet, ou clé de l'élément ingéré.
    pub chemin: String,
    pub rapport: RapportPersonas,
}

/// Les corpus de personas du projet. Sans la capacité `disque`, seuls les
/// corpus ingérés sont rendus — ce n'est pas une erreur.
pub async fn corpus_projet(db: &Db, projet_id: i64, disque: bool) -> AppResult<Vec<Corpus>> {
    let mut corpus = Vec::new();
    let mut deja = Vec::<String>::new();

    for e in projets::lister_connaissance(db, projet_id).await? {
        if e.type_code != "personas" || e.parent_id.is_some() {
            continue;
        }
        let corps = serde_json::from_str::<Value>(&e.valeur)
            .ok()
            .and_then(|v| v.get("corps").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_default();
        let cle = e.cle.unwrap_or_default();
        deja.push(cle.clone());
        corpus.push(Corpus {
            origine: "connaissance",
            chemin: format!(".solo/personas/{cle}.md"),
            rapport: analyser(&corps),
        });
    }

    if !disque {
        return Ok(corpus);
    }
    let Some(projet) = projets::obtenir_projet(db, projet_id).await? else {
        return Ok(corpus);
    };
    let racine = PathBuf::from(&projet.chemin);
    for (dossier, tout_markdown) in DOSSIERS {
        for fichier in fichiers(&racine.join(dossier), tout_markdown) {
            let nom = fichier
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            // Un `.solo/personas/x.md` déjà ingéré est rendu par sa version en
            // base ; le relire ici le montrerait deux fois.
            if dossier == ".solo/personas" && deja.contains(&nom) {
                continue;
            }
            let Ok(texte) = std::fs::read_to_string(&fichier) else {
                continue;
            };
            let rapport = analyser(&texte);
            if rapport.fiches.is_empty() {
                continue;
            }
            corpus.push(Corpus {
                origine: "fichier",
                chemin: relatif(&racine, &fichier),
                rapport,
            });
        }
    }
    Ok(corpus)
}

/// Les markdown candidats d'un dossier (non récursif), triés par nom.
fn fichiers(dossier: &Path, tout_markdown: bool) -> Vec<PathBuf> {
    let Ok(lecture) = std::fs::read_dir(dossier) else {
        return Vec::new();
    };
    let mut v: Vec<PathBuf> = lecture
        .filter_map(Result::ok)
        .filter(|e| e.metadata().map(|m| m.is_file() && m.len() <= TAILLE_MAX).unwrap_or(false))
        .map(|e| e.path())
        .filter(|p| {
            let nom = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if tout_markdown {
                nom.to_lowercase().ends_with(".md")
            } else {
                est_rapport_personas(&nom)
            }
        })
        .collect();
    v.sort();
    v
}

fn relatif(racine: &Path, fichier: &Path) -> String {
    fichier
        .strip_prefix(racine)
        .unwrap_or(fichier)
        .to_string_lossy()
        .replace('\\', "/")
}
