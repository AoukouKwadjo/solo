//! L'exécutable d'un accès : une app livrée en build (APK, installateur…).
//!
//! Un accès n'est pas un script. Un script **produit** l'exécutable sur la
//! machine ; l'accès **y mène** : il déclare le fichier produit (`build`) et sa
//! version (`version`), et son bouton lance le fichier sur la machine ou le
//! télécharge au téléphone.
//!
//! Un build publié ailleurs (release git, store) déclare son adresse dans
//! `build` et, s'il est aussi construit sur la machine, son chemin dans
//! `fichier` : le téléphone suit l'adresse, joignable même machine éteinte,
//! et la machine lance son fichier.
//!
//! Ce module est pur : il dit si un chemin déclaré peut désigner un exécutable
//! du projet, sans toucher au disque. L'agent vérifie ensuite que le fichier
//! existe et ne sort pas du dossier du projet.

use std::path::{Component, Path, PathBuf};

use crate::db::Db;
use crate::error::AppResult;

/// Les extensions d'un exécutable ou d'un paquet d'installation. Rien d'autre
/// ne peut être servi : un accès qui déclarerait `build: .env` est refusé.
pub const EXTENSIONS_BUILD: &[&str] = &[
    "apk", "aab", "ipa", "exe", "msi", "msix", "appx", "appinstaller", "dmg", "pkg", "appimage",
    "deb", "rpm",
];

/// Ce qu'un accès déclare de son build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildAcces {
    /// Chemin relatif au dossier du projet, tel qu'écrit : `fichier` s'il est
    /// déclaré, sinon `build` (une adresse y sera refusée par `chemin_build`).
    pub chemin: String,
    /// La version écrite dans l'accès, si elle l'est.
    pub version: Option<String>,
}

/// Le chemin relatif d'un exécutable du projet, si `declare` peut en être un.
// SECURITY: refuse tout ce qui pourrait sortir du dossier du projet (chemin
// absolu, lecteur, `..`) et tout fichier qui n'est pas un exécutable : ce
// chemin décide de ce que l'agent sert au téléphone.
pub fn chemin_build(declare: &str) -> Option<PathBuf> {
    let declare = declare.trim().replace('\\', "/");
    if declare.is_empty() || declare.contains(':') {
        return None;
    }
    let chemin = Path::new(&declare);
    let mut propre = PathBuf::new();
    for partie in chemin.components() {
        match partie {
            Component::Normal(p) => propre.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    let extension = propre.extension()?.to_str()?.to_ascii_lowercase();
    EXTENSIONS_BUILD
        .contains(&extension.as_str())
        .then_some(propre)
}

/// Le nom sous lequel l'exécutable est téléchargé : `<projet>-<version>.<ext>`,
/// pour qu'un téléphone qui en garde plusieurs sache lequel est lequel.
pub fn nom_telechargement(projet: &str, version: Option<&str>, chemin: &Path) -> String {
    let propre = |s: &str| -> String {
        s.chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '-' })
            .collect::<String>()
            .trim_matches(|c| c == '-' || c == '.')
            .to_string()
    };
    let extension = chemin
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin")
        .to_ascii_lowercase();
    let nom = Some(propre(projet)).filter(|n| !n.is_empty()).unwrap_or_else(|| "app".into());
    match version.map(propre).filter(|v| !v.is_empty()) {
        Some(v) => format!("{nom}-{v}.{extension}"),
        None => format!("{nom}.{extension}"),
    }
}

/// Le build déclaré par l'accès `code` du projet, s'il en déclare un.
pub async fn build_acces(db: &Db, projet_id: i64, code: &str) -> AppResult<Option<BuildAcces>> {
    let ligne: Option<(Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT json_extract(e.valeur, '$.props.build'), \
                json_extract(e.valeur, '$.props.fichier'), \
                CAST(json_extract(e.valeur, '$.props.version') AS TEXT) \
         FROM element_connaissance e JOIN type_connaissance t ON t.id = e.type_id \
         WHERE t.code = 'acces' AND e.projet_id = ? AND json_valid(e.valeur) \
           AND (json_extract(e.valeur, '$.props.code') = ? OR e.cle = ?) \
         ORDER BY e.id LIMIT 1",
    )
    .bind(projet_id)
    .bind(code)
    .bind(code)
    .fetch_optional(db)
    .await?;
    let rempli = |s: Option<String>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    Ok(ligne.and_then(|(b, f, v)| {
        let chemin = rempli(f).or_else(|| rempli(b))?;
        let version = rempli(v);
        Some(BuildAcces { chemin, version })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_executable_du_projet_passe() {
        assert_eq!(
            chemin_build("apps/mobile/build/app/outputs/flutter-apk/app-release.apk"),
            Some(PathBuf::from("apps/mobile/build/app/outputs/flutter-apk/app-release.apk"))
        );
        assert_eq!(
            chemin_build(r".\target\release\bundle\nsis\Solo_0.1.0_x64-setup.EXE"),
            Some(PathBuf::from("target/release/bundle/nsis/Solo_0.1.0_x64-setup.EXE"))
        );
    }

    #[test]
    fn rien_ne_sort_du_projet_et_rien_d_autre_qu_un_executable() {
        for refuse in [
            "",
            "../autre/app.apk",
            "build/../../app.apk",
            "/etc/app.apk",
            "C:/Windows/app.exe",
            r"C:\app.exe",
            "//serveur/partage/app.exe",
            ".env",
            "storage/app.sqlite",
            "build/app",
            "app.apk.txt",
        ] {
            assert_eq!(chemin_build(refuse), None, "« {refuse} » devait être refusé");
        }
    }

    #[test]
    fn le_nom_porte_le_projet_et_la_version() {
        let apk = Path::new("build/app-release.apk");
        assert_eq!(nom_telechargement("SIGA", Some("1.4.2+7"), apk), "SIGA-1.4.2-7.apk");
        assert_eq!(nom_telechargement("Mon projet", None, apk), "Mon-projet.apk");
        assert_eq!(nom_telechargement("/../", Some("../x"), apk), "app-x.apk");
    }
}
