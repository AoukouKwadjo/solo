//! Point d'entrée de l'agent. Volontairement nu : toute la logique est dans la
//! bibliothèque, pour rester testable.
//!
//! Sur la machine, le serveur porte son icône dans la barre des tâches
//! (`plateau`) ; `--sans-plateau` l'en dispense. En version optimisée, aucune
//! console ne s'ouvre : lancé au démarrage de Windows, seul le serveur part.

#![cfg_attr(all(windows, feature = "plateau", not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(feature = "plateau")]
mod plateau;

fn main() -> anyhow::Result<()> {
    #[cfg(feature = "plateau")]
    if !std::env::args().any(|a| a == "--sans-plateau") {
        return plateau::lancer();
    }
    tokio::runtime::Runtime::new()?.block_on(solo_agent::demarrer())
}
