//! Test de session **S1** — phase D, idéation `architecture-noyau`.
//!
//! L'idéation pose que le cœur ne contient **aucun accès système**, et que la
//! cible de compilation (le navigateur) sert de test à la règle. Cette cible
//! n'existe pas encore : `archi-coeur-portable` doit d'abord sortir le disque et
//! le keyring du cœur. En attendant, on verrouille la moitié qui est **déjà**
//! acquise et qu'une simple étourderie ferait régresser : le cœur ne connaît pas
//! Tauri, ni comme dépendance, ni dans son code.
//!
//! Ce test ne juge pas les accès système restants — ils sont assumés et
//! documentés dans `lib.rs`. Il tient la frontière des crates.

use std::path::{Path, PathBuf};

fn racine_crate() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Retire les commentaires TOML : les mentions de Tauri dans la documentation du
/// manifeste sont légitimes, une dépendance ne l'est pas.
fn sans_commentaires(contenu: &str) -> String {
    contenu
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Tous les fichiers `.rs` sous un dossier, récursivement.
fn sources_rust(dossier: &Path, trouves: &mut Vec<PathBuf>) {
    let entrees = std::fs::read_dir(dossier).expect("dossier de sources lisible");
    for entree in entrees.flatten() {
        let chemin = entree.path();
        if chemin.is_dir() {
            sources_rust(&chemin, trouves);
        } else if chemin.extension().is_some_and(|e| e == "rs") {
            trouves.push(chemin);
        }
    }
}

#[test]
fn le_manifeste_du_coeur_ne_depend_pas_de_tauri() {
    let manifeste = std::fs::read_to_string(racine_crate().join("Cargo.toml")).unwrap();
    for ligne in sans_commentaires(&manifeste).lines() {
        assert!(
            !ligne.contains("tauri"),
            "dépendance Tauri dans le manifeste du cœur : {ligne}\n\
             Le cœur doit compiler pour le navigateur, où Tauri n'existe pas."
        );
    }
}

#[test]
fn aucune_source_du_coeur_n_utilise_tauri() {
    let mut fichiers = Vec::new();
    sources_rust(&racine_crate().join("src"), &mut fichiers);
    assert!(!fichiers.is_empty(), "le cœur doit avoir des sources");

    for fichier in fichiers {
        let contenu = std::fs::read_to_string(&fichier).unwrap();
        // On vise l'usage du crate (`tauri::`, `use tauri`), pas le mot : le
        // Context Engine détecte légitimement des projets de type "tauri" et
        // manipule des chemins `src-tauri/`.
        for (n, ligne) in contenu.lines().enumerate() {
            let interdit = ligne.contains("tauri::")
                || ligne.trim_start().starts_with("use tauri")
                || ligne.contains("extern crate tauri");
            assert!(
                !interdit,
                "{}:{} utilise Tauri dans le cœur : {}\n\
                 Les commandes IPC vivent dans le crate de la fenêtre.",
                fichier.display(),
                n + 1,
                ligne.trim()
            );
        }
    }
}
