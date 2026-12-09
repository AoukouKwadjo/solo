//! Servir l'interface — le moment où Solo cesse d'être une fenêtre.
//!
//! L'agent sert les fichiers construits par Vite. La **même** interface tourne
//! alors dans la fenêtre et dans un navigateur, sans réécriture : c'est tout
//! l'intérêt d'avoir un contrat de commandes indépendant du transport
//! (idéation `architecture-noyau`, tâche `archi-transport`).

use std::path::PathBuf;

/// Où trouver les fichiers de l'interface, dans l'ordre de préférence :
///
/// 1. `SOLO_UI` — le choix explicite, utile pour un déploiement ;
/// 2. `ui/` à côté de l'exécutable — la disposition d'un paquet installé ;
/// 3. `dist/` à la racine du dépôt — le développement, sans rien configurer.
///
/// Renvoie `None` si rien n'est trouvé : l'agent sert alors uniquement son
/// contrat, ce qui reste parfaitement valide (la fenêtre n'a pas besoin de lui
/// pour son interface).
pub fn dossier_interface() -> Option<PathBuf> {
    if let Ok(explicite) = std::env::var("SOLO_UI") {
        let chemin = PathBuf::from(explicite);
        if chemin.join("index.html").is_file() {
            return Some(chemin);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dossier) = exe.parent() {
            let a_cote = dossier.join("ui");
            if a_cote.join("index.html").is_file() {
                return Some(a_cote);
            }
        }
    }

    // `crates/solo-agent` → racine du dépôt : deux niveaux au-dessus.
    let depot = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join("dist"));
    match depot {
        Some(dist) if dist.join("index.html").is_file() => Some(dist),
        _ => None,
    }
}
