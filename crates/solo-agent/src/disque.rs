//! Parcours de l'arborescence de la machine.
//!
//! C'est la **deuxième issue** de `archi-capacites` : *déporter*. Un onglet de
//! navigateur n'a pas de sélecteur de fichiers natif, mais l'agent, lui, est sur
//! la machine — il peut lister les dossiers et laisser l'interface les afficher.
//! Le client ne suppose donc plus, et ne se contente pas non plus de masquer.
//!
// SECURITY: expose l'arborescence de la machine sur l'API locale. C'est le même
// pouvoir que le runner (`dir` / `ls` faisaient déjà cela), derrière le même
// jeton et la même écoute 127.0.0.1. **Aucun contenu de fichier n'est renvoyé**,
// seulement des noms et des chemins. Le déploiement en ligne n'annonce pas cette
// capacité (cf. `capacites.rs`).

use serde::Serialize;

use crate::error::AppResult;

/// Une entrée d'un dossier.
#[derive(Debug, Serialize)]
pub struct Entree {
    pub nom: String,
    pub chemin: String,
    pub dossier: bool,
}

/// Le contenu d'un dossier, et de quoi remonter.
#[derive(Debug, Serialize)]
pub struct Parcours {
    /// Chemin courant. Vide = la liste des racines (lecteurs sous Windows).
    pub chemin: String,
    /// Dossier parent, `None` à la racine.
    pub parent: Option<String>,
    pub entrees: Vec<Entree>,
}

/// Racines du système : les lecteurs sous Windows, `/` ailleurs.
fn racines() -> Vec<Entree> {
    #[cfg(windows)]
    {
        // Pas d'appel système : on teste les lettres, ce qui suffit et évite une
        // dépendance pour trois lignes.
        ('A'..='Z')
            .map(|l| format!("{l}:\\"))
            .filter(|c| std::path::Path::new(c).is_dir())
            .map(|chemin| Entree {
                nom: chemin.clone(),
                chemin,
                dossier: true,
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        vec![Entree {
            nom: "/".into(),
            chemin: "/".into(),
            dossier: true,
        }]
    }
}

/// Liste le contenu d'un dossier. `chemin` vide ou absent → les racines.
///
/// `dossiers_seulement` sert au choix d'un emplacement ; sinon on renvoie aussi
/// les fichiers, filtrés par extension si `extensions` est fourni.
pub fn parcourir(
    chemin: Option<&str>,
    dossiers_seulement: bool,
    extensions: &[String],
) -> AppResult<Parcours> {
    let chemin = chemin.unwrap_or("").trim().to_string();
    if chemin.is_empty() {
        return Ok(Parcours {
            chemin: String::new(),
            parent: None,
            entrees: racines(),
        });
    }

    let base = std::path::Path::new(&chemin);
    if !base.is_dir() {
        return Err(anyhow::anyhow!("dossier introuvable : {chemin}").into());
    }

    let mut entrees = Vec::new();
    for entree in std::fs::read_dir(base).map_err(anyhow::Error::from)? {
        // Une entrée illisible (permission, lien cassé) ne doit pas faire échouer
        // tout le parcours : on la saute.
        let Ok(entree) = entree else { continue };
        let Ok(meta) = entree.metadata() else { continue };
        let nom = entree.file_name().to_string_lossy().to_string();
        // Les dossiers cachés encombrent sans servir au choix d'un emplacement.
        if nom.starts_with('.') {
            continue;
        }
        let dossier = meta.is_dir();
        if !dossier {
            if dossiers_seulement {
                continue;
            }
            if !extensions.is_empty() {
                let ext = std::path::Path::new(&nom)
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if !extensions.iter().any(|e| e.to_lowercase() == ext) {
                    continue;
                }
            }
        }
        entrees.push(Entree {
            nom,
            chemin: entree.path().to_string_lossy().to_string(),
            dossier,
        });
    }

    // Dossiers d'abord, puis par nom : l'ordre du système ne veut rien dire.
    entrees.sort_by(|a, b| b.dossier.cmp(&a.dossier).then_with(|| a.nom.cmp(&b.nom)));

    Ok(Parcours {
        chemin: base.to_string_lossy().to_string(),
        parent: base
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            // Sous Windows, le parent de `C:\` est `""` : on le rend explicite
            // pour que l'interface propose « remonter aux lecteurs ».
            .filter(|p| !p.is_empty() || base.parent().is_some()),
        entrees,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier_jetable(nom: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("solo_disque_{}_{nom}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sous-dossier")).unwrap();
        std::fs::write(d.join("image.PNG"), "x").unwrap();
        std::fs::write(d.join("notes.txt"), "x").unwrap();
        std::fs::create_dir_all(d.join(".cache")).unwrap();
        d
    }

    #[test]
    fn sans_chemin_on_liste_les_racines() {
        let p = parcourir(None, true, &[]).unwrap();
        assert!(p.chemin.is_empty());
        assert!(p.parent.is_none());
        assert!(!p.entrees.is_empty(), "au moins une racine");
        assert!(p.entrees.iter().all(|e| e.dossier));
    }

    #[test]
    fn dossiers_seulement_ecarte_les_fichiers() {
        let d = dossier_jetable("dossiers");
        let p = parcourir(Some(&d.to_string_lossy()), true, &[]).unwrap();
        assert_eq!(p.entrees.len(), 1, "le sous-dossier, et rien d'autre");
        assert_eq!(p.entrees[0].nom, "sous-dossier");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn le_filtre_d_extension_ignore_la_casse() {
        let d = dossier_jetable("extensions");
        let p = parcourir(Some(&d.to_string_lossy()), false, &["png".into()]).unwrap();
        let noms: Vec<_> = p.entrees.iter().map(|e| e.nom.as_str()).collect();
        assert!(noms.contains(&"image.PNG"), "eu {noms:?}");
        assert!(!noms.contains(&"notes.txt"));
        // Les dossiers restent : on doit pouvoir continuer à naviguer.
        assert!(noms.contains(&"sous-dossier"));
        // Le caché est écarté.
        assert!(!noms.contains(&".cache"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn un_dossier_inexistant_est_une_erreur_lisible() {
        let erreur = parcourir(Some("Z:\\nexiste-pas-du-tout"), true, &[]).unwrap_err();
        assert!(erreur.to_string().contains("introuvable"));
    }
}
