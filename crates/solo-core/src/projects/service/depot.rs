//! Le dépôt distant d'un projet : l'**hôte** de son remote git (`github.com`),
//! pour que la liste des projets montre où il existe hors de la machine.
//!
//! Lu dans `.git/config`, sans lancer `git` : la liste se calcule à chaque
//! ouverture, pour des dizaines de projets, et lire un petit fichier ne coûte
//! rien. Derrière la porte `systeme-natif` (il lit le disque) ; l'analyse, elle,
//! est pure.

use std::path::{Path, PathBuf};

/// L'hôte du dépôt distant du projet rangé dans `chemin`, s'il en a un.
pub(crate) fn hote_du_projet(chemin: &str) -> Option<String> {
    let config = std::fs::read_to_string(fichier_config(Path::new(chemin))?).ok()?;
    hote_depot(&config)
}

/// `.git` est un dossier, ou — dans un worktree, un sous-module — un fichier
/// `gitdir: …` ; la configuration commune est alors au bout de `commondir`.
fn fichier_config(racine: &Path) -> Option<PathBuf> {
    let git = racine.join(".git");
    if git.is_dir() {
        return Some(git.join("config"));
    }
    let lien = std::fs::read_to_string(&git).ok()?;
    let gitdir = racine.join(lien.trim().strip_prefix("gitdir:")?.trim());
    let commun = std::fs::read_to_string(gitdir.join("commondir"))
        .map(|c| gitdir.join(c.trim()))
        .unwrap_or(gitdir);
    Some(commun.join("config"))
}

/// L'hôte du remote `origin` (à défaut, du premier remote) d'un `.git/config`.
///
// SECURITY: une adresse HTTPS peut porter un identifiant ou un jeton
// (`https://moi:ghp_…@github.com/…`). On ne rend que l'**hôte** : rien de ce
// qui précède `@` ne sort d'ici, et la liste des projets voyage jusqu'au
// téléphone.
pub(crate) fn hote_depot(config: &str) -> Option<String> {
    let mut section: Option<String> = None;
    let mut premier: Option<String> = None;
    for ligne in config.lines() {
        let l = ligne.trim();
        if l.starts_with('[') {
            section = l
                .strip_prefix("[remote \"")
                .and_then(|r| r.strip_suffix("\"]"))
                .map(str::to_string);
            continue;
        }
        let Some(remote) = &section else { continue };
        let Some((cle, valeur)) = l.split_once('=') else { continue };
        if cle.trim() != "url" {
            continue;
        }
        let Some(hote) = hote_url(valeur.trim()) else { continue };
        if remote == "origin" {
            return Some(hote);
        }
        premier.get_or_insert(hote);
    }
    premier
}

/// `https://hote/…`, `ssh://user@hote:22/…`, `git@hote:chemin`. Un chemin sur
/// le disque (`C:/depots/x.git`, `/srv/x.git`, `file://…`) n'a pas d'hôte : ce
/// n'est pas « ailleurs ».
fn hote_url(url: &str) -> Option<String> {
    let reste = match url.split_once("://") {
        Some((schema, _)) if schema.eq_ignore_ascii_case("file") => return None,
        Some((_, reste)) => reste,
        None => {
            // Forme scp : `utilisateur@hote:chemin`. Une lettre de lecteur
            // Windows (`C:/…`) a la même forme, sans `@`.
            let (avant, _) = url.split_once(':')?;
            if !avant.contains('@') {
                return None;
            }
            avant
        }
    };
    let autorite = reste.split(['/', '?', '#']).next().unwrap_or("");
    let hote = autorite.rsplit('@').next().unwrap_or("");
    // `[::1]:22` garde ses crochets ; ailleurs, on retire le port.
    let hote = if hote.starts_with('[') {
        hote.split_once(']').map(|(h, _)| &h[1..]).unwrap_or(hote)
    } else {
        hote.split(':').next().unwrap_or("")
    };
    let hote = hote.trim().to_ascii_lowercase();
    (!hote.is_empty()).then_some(hote)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rend_l_hote_d_origin_sous_toutes_ses_formes() {
        for (url, attendu) in [
            ("https://github.com/moi/solo.git", "github.com"),
            ("git@gitlab.com:groupe/projet.git", "gitlab.com"),
            ("ssh://git@git.exemple.fr:2222/x/y.git", "git.exemple.fr"),
            ("https://Bitbucket.org/a/b", "bitbucket.org"),
        ] {
            let config = format!("[core]\n\tbare = false\n[remote \"origin\"]\n\turl = {url}\n");
            assert_eq!(hote_depot(&config).as_deref(), Some(attendu), "{url}");
        }
    }

    #[test]
    fn un_identifiant_dans_l_adresse_ne_sort_jamais() {
        let config = "[remote \"origin\"]\n\turl = https://moi:ghp_SECRET123@github.com/moi/x.git\n";
        let hote = hote_depot(config).unwrap();
        assert_eq!(hote, "github.com");
        assert!(!hote.contains("SECRET") && !hote.contains("moi"));
    }

    #[test]
    fn origin_passe_devant_et_un_chemin_local_n_est_pas_un_depot_distant() {
        let config = "[remote \"miroir\"]\n\turl = https://a.fr/x\n[remote \"origin\"]\n\turl = https://b.fr/x\n";
        assert_eq!(hote_depot(config).as_deref(), Some("b.fr"));
        let seul = "[remote \"miroir\"]\n\turl = https://a.fr/x\n";
        assert_eq!(hote_depot(seul).as_deref(), Some("a.fr"));
        for local in ["C:/depots/x.git", "/srv/git/x.git", "file:///srv/x.git", "../x"] {
            let c = format!("[remote \"origin\"]\n\turl = {local}\n");
            assert_eq!(hote_depot(&c), None, "{local}");
        }
        assert_eq!(hote_depot("[core]\n\tbare = false\n"), None);
    }
}
