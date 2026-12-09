//! Jeton d'accès à l'API locale de l'agent (`X-Bridge-Token`).
//!
// SECURITY: ce jeton n'est PAS un secret du vault et n'est PAS la clé maître —
// la règle 3 de security.md (« la clé maître ne touche jamais le disque ») reste
// entière. C'est un jeton d'authentification de boucle locale : l'agent n'écoute
// que sur 127.0.0.1, et le jeton empêche qu'une autre application de la machine
// pilote Solo à l'insu de l'utilisateur. Il est écrit dans le dossier de données
// de l'utilisateur, seul endroit que la fenêtre et l'agent partagent avant tout
// échange. Il est vérifié à chaque requête, jamais mis en cache (règle 5).

use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use rand::rngs::OsRng;
use rand::RngCore;

/// Nom du fichier qui porte le jeton, dans le dossier de données.
const FICHIER: &str = "agent-jeton";

pub fn chemin(dossier_donnees: &Path) -> PathBuf {
    dossier_donnees.join(FICHIER)
}

/// Lit le jeton du dossier de données, ou en génère un (256 bits) au premier
/// démarrage. Le même fichier est lu par la fenêtre pour s'authentifier.
pub fn charger_ou_creer(dossier_donnees: &Path) -> anyhow::Result<String> {
    let chemin = chemin(dossier_donnees);
    if let Ok(existant) = std::fs::read_to_string(&chemin) {
        let existant = existant.trim().to_string();
        if !existant.is_empty() {
            return Ok(existant);
        }
    }
    let mut octets = [0u8; 32];
    OsRng.fill_bytes(&mut octets);
    let jeton = B64.encode(octets);
    std::fs::write(&chemin, &jeton)?;
    Ok(jeton)
}

/// Compare le jeton présenté à celui attendu, en temps constant sur la longueur
/// commune : une comparaison naïve renseigne un attaquant local sur le préfixe.
pub fn correspond(attendu: &str, presente: &str) -> bool {
    let (a, p) = (attendu.as_bytes(), presente.as_bytes());
    if a.len() != p.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(p.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier_jetable() -> PathBuf {
        let d = std::env::temp_dir().join(format!("solo_jeton_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn genere_puis_relit_le_meme_jeton() {
        let dossier = dossier_jetable();
        let _ = std::fs::remove_file(chemin(&dossier));
        let premier = charger_ou_creer(&dossier).unwrap();
        assert!(premier.len() >= 40, "jeton trop court : {premier}");
        let second = charger_ou_creer(&dossier).unwrap();
        assert_eq!(premier, second, "le jeton doit être stable entre deux démarrages");
        let _ = std::fs::remove_dir_all(&dossier);
    }

    #[test]
    fn refuse_un_jeton_different() {
        assert!(correspond("abc", "abc"));
        assert!(!correspond("abc", "abd"));
        assert!(!correspond("abc", "ab"));
        assert!(!correspond("abc", ""));
    }
}
