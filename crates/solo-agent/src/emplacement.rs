//! Où vivent les données de Solo sur la machine — **sans Tauri**.
//!
//! La fenêtre obtenait ce chemin par `app_data_dir()`. L'agent ne peut pas :
//! il n'a pas de contexte Tauri, et il devra tourner sur un serveur Linux. On
//! recalcule donc le même emplacement à partir des conventions de l'OS, avec
//! l'identifiant de bundle déclaré dans `tauri.conf.json`.

use std::path::PathBuf;

/// Identifiant de bundle de l'app — doit rester aligné sur `tauri.conf.json`,
/// sinon l'agent et la fenêtre ne parleraient pas de la même base.
pub const IDENTIFIANT: &str = "com.aaa.solo";

/// Dossier de données de l'app, créé au besoin.
///
/// Windows : `%APPDATA%\com.aaa.solo` · macOS : `~/Library/Application
/// Support/com.aaa.solo` · Linux : `~/.local/share/com.aaa.solo`.
pub fn dossier_donnees() -> anyhow::Result<PathBuf> {
    let base = dirs::data_dir()
        .ok_or_else(|| anyhow::anyhow!("dossier de données de l'utilisateur introuvable"))?;
    let dossier = base.join(IDENTIFIANT);
    std::fs::create_dir_all(&dossier)?;
    Ok(dossier)
}

/// Chemin du fichier SQLite, dans le dossier de données.
pub fn chemin_base() -> anyhow::Result<PathBuf> {
    Ok(dossier_donnees()?.join("solo.db"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_chemin_de_base_porte_l_identifiant_et_le_fichier() {
        let chemin = chemin_base().unwrap();
        assert!(chemin.ends_with("solo.db"));
        assert!(chemin.parent().unwrap().ends_with(IDENTIFIANT));
    }
}
