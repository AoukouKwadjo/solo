//! Logique du Command Runner : exécution de commandes shell, lancement de
//! process détachés. Les actions sensibles exigent une confirmation remontée à
//! l'UI (cf. .claude/rules/security.md, architecture.md).

use std::process::Command;

use crate::error::AppResult;

use super::model::ResultatCommande;

/// Exécute une commande shell jusqu'à sa fin et capture sa sortie.
// SECURITY: exécute une commande arbitraire fournie par l'appelant. C'est l'UI
// qui doit confirmer toute action sensible avant d'appeler cette fonction
// (le runner ne décide jamais seul — cf. architecture.md).
pub fn executer(commande: &str, cwd: Option<&str>) -> AppResult<ResultatCommande> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", commande]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", commande]);
        c
    };
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let sortie = cmd.output().map_err(anyhow::Error::from)?;
    Ok(ResultatCommande {
        code: sortie.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&sortie.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&sortie.stderr).into_owned(),
    })
}

/// Ouvre un chemin (dossier/fichier) ou une URL avec l'app par défaut de l'OS.
pub fn ouvrir(cible: &str) -> AppResult<()> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("explorer");
        c.arg(cible);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(cible);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(cible);
        c
    };
    // explorer renvoie un code non nul même en cas de succès → on détache.
    cmd.spawn().map_err(anyhow::Error::from)?;
    Ok(())
}

/// Lance une **commande shell** en arrière-plan (détachée), sans attendre.
/// Sert la séquence de lancement d'un projet (serveur, éditeur, URL, commandes).
// SECURITY: exécute une commande arbitraire ; la confirmation des actions
// sensibles est de la responsabilité de l'UI (cf. architecture.md).
pub fn lancer_commande(commande: &str, cwd: Option<&str>) -> AppResult<()> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", commande]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", commande]);
        c
    };
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.spawn().map_err(anyhow::Error::from)?;
    Ok(())
}

/// Crée un dossier (et ses parents) au chemin donné. Prépare l'espace de travail
/// d'un projet lors du « Lancer ». Idempotent.
pub fn creer_dossier(chemin: &str) -> AppResult<()> {
    std::fs::create_dir_all(chemin).map_err(anyhow::Error::from)?;
    Ok(())
}

/// Ouvre une **nouvelle fenêtre terminal** exécutant une commande, détachée.
/// Sert le scaffolding de création (lancer la CLI d'init d'un projet) ; le
/// terminal reste ouvert pour que l'utilisateur suive la sortie.
// SECURITY: exécute une commande arbitraire dans un terminal ; la confirmation
// des actions sensibles est de la responsabilité de l'UI (cf. architecture.md).
pub fn ouvrir_terminal(commande: &str, cwd: Option<&str>) -> AppResult<()> {
    let mut cmd = if cfg!(windows) {
        // `start "" cmd /K <cmd>` ouvre une console qui reste ouverte après la commande.
        let mut c = Command::new("cmd");
        c.args(["/C", "start", "", "cmd", "/K", commande]);
        c
    } else if cfg!(target_os = "macos") {
        // Terminal.app via osascript (échappe les guillemets de la commande).
        let script = format!(
            "tell application \"Terminal\" to do script \"{}\"",
            commande.replace('\\', "\\\\").replace('"', "\\\"")
        );
        let mut c = Command::new("osascript");
        c.args(["-e", &script]);
        c
    } else {
        // Linux : émulateur générique, repli xterm.
        let mut c = Command::new("x-terminal-emulator");
        c.args(["-e", "sh", "-c", commande]);
        c
    };
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.spawn().map_err(anyhow::Error::from)?;
    Ok(())
}

/// Lance un programme en arrière-plan (détaché), sans attendre sa fin.
// SECURITY: démarre un processus externe ; confirmation côté UI.
pub fn lancer_detache(programme: &str, args: &[String], cwd: Option<&str>) -> AppResult<()> {
    let mut cmd = Command::new(programme);
    cmd.args(args);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.spawn().map_err(anyhow::Error::from)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executer_capture_la_sortie() {
        let r = executer("echo solo", None).unwrap();
        assert_eq!(r.code, 0);
        assert!(r.stdout.contains("solo"));
    }

    #[test]
    fn creer_dossier_cree_les_parents() {
        let dir = std::env::temp_dir().join(format!("solo_mkdir_{}", std::process::id()));
        let cible = dir.join("a").join("b").join("c");
        creer_dossier(&cible.to_string_lossy()).unwrap();
        assert!(cible.is_dir());
        // Idempotent : un second appel ne doit pas échouer.
        creer_dossier(&cible.to_string_lossy()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
