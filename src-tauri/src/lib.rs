//! La fenêtre Solo — devenue un **client**.
//!
//! Elle n'ouvre plus la base et ne porte plus de logique métier : l'agent
//! (`solo-agent`) en est propriétaire, et le front l'appelle en HTTP. Ce qui
//! reste ici est exactement ce qu'un navigateur ne sait pas faire : ouvrir une
//! fenêtre native, les sélecteurs de fichiers, et s'assurer que l'agent tourne.
//!
//! Voir `.solo/idee/techno/architecture-noyau.md` (tâche `archi-base-agent`).

// Le cœur reste ré-exporté pour `crate::error`, utilisé par les commandes.
pub use solo_core::error;

mod agent;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|_app| {
            // L'agent détient les données. S'il ne tourne pas, on le lance
            // détaché : il doit survivre à la fermeture de cette fenêtre.
            if let Err(e) = agent::assurer_agent() {
                eprintln!("agent indisponible : {e}");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![agent::contexte_agent])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
