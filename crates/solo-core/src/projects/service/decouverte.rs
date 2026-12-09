//! Découverte de projets par scan d'un répertoire racine (décision « scan
//! proposé + validation » : on détecte et propose, l'UI valide l'import).
//! Détection déterministe par marqueurs (pas d'IA).

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::AppResult;

#[derive(Debug, Serialize)]
pub struct ProjetDetecte {
    pub nom: String,
    pub chemin: String,
    #[serde(rename = "type")]
    pub type_detecte: Option<String>,
    pub deja_gere: bool,
    /// Contient un dossier `.solo/` → connaissance ingérable à l'import.
    pub a_solo: bool,
}

#[derive(Debug, Deserialize)]
pub struct ImportProjet {
    pub nom: String,
    pub chemin: String,
    #[serde(rename = "type", default)]
    pub type_projet: Option<String>,
}

/// Type de stack deviné à partir des marqueurs présents dans le dossier.
fn detecter_type(dir: &Path) -> Option<String> {
    let a = |f: &str| dir.join(f).exists();
    if a("src-tauri") || a("tauri.conf.json") {
        Some("tauri".into())
    } else if a("Cargo.toml") {
        Some("rust".into())
    } else if a("composer.json") || a("artisan") {
        Some("laravel".into())
    } else if a("pom.xml") || a("build.gradle") {
        Some("spring".into())
    } else if a("pubspec.yaml") {
        Some("flutter".into())
    } else if a("package.json") {
        Some("node".into())
    } else if a(".git") {
        Some("git".into())
    } else {
        None
    }
}

fn est_projet(dir: &Path) -> bool {
    detecter_type(dir).is_some() || dir.join(".claude").exists()
}

/// Scanne les sous-dossiers immédiats de `racine` et propose les projets détectés.
pub async fn scanner(db: &Db, racine: &str) -> AppResult<Vec<ProjetDetecte>> {
    let geres: Vec<String> = sqlx::query_scalar("SELECT chemin FROM projet")
        .fetch_all(db)
        .await?;
    let geres: HashSet<String> = geres.into_iter().collect();

    let mut out = Vec::new();
    let entries = std::fs::read_dir(racine).map_err(anyhow::Error::from)?;
    for entry in entries {
        let path = entry.map_err(anyhow::Error::from)?.path();
        if !path.is_dir() || !est_projet(&path) {
            continue;
        }
        let chemin = path.to_string_lossy().to_string();
        let nom = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| chemin.clone());
        let a_solo = path.join(".solo").is_dir();
        out.push(ProjetDetecte {
            nom,
            type_detecte: detecter_type(&path),
            deja_gere: geres.contains(&chemin),
            a_solo,
            chemin,
        });
    }
    out.sort_by(|a, b| a.nom.to_lowercase().cmp(&b.nom.to_lowercase()));
    Ok(out)
}

/// Importe les projets sélectionnés (source_detection = `scan`). Ignore les
/// chemins déjà gérés (UNIQUE). Pour chaque projet réellement créé qui contient
/// un dossier `.solo/`, ingère sa connaissance (initialise le projet — surtout
/// ses infos). Renvoie le nombre réellement créé.
pub async fn importer(db: &Db, projets: &[ImportProjet]) -> AppResult<u32> {
    let mut n = 0;
    for p in projets {
        // INSERT OR IGNORE : `rows_affected() == 0` si le chemin (UNIQUE) existe déjà.
        // L'uid est exigé par le déclencheur de `archi-id-interne` (S5) : un
        // projet reçoit son identité en entrant, par le scan comme à la main.
        let res = sqlx::query(
            "INSERT OR IGNORE INTO projet (nom, chemin, source_detection, type, uid) \
             VALUES (?, ?, 'scan', ?, ?)",
        )
        .bind(&p.nom)
        .bind(&p.chemin)
        .bind(&p.type_projet)
        .bind(crate::identite::nouvel_uid())
        .execute(db)
        .await?;

        if res.rows_affected() > 0 {
            n += 1;
            let id = res.last_insert_rowid();
            // Initialisation depuis `.solo/` (best-effort : une connaissance
            // malformée ne doit pas faire échouer l'import).
            if Path::new(&p.chemin).join(".solo").is_dir() {
                let _ = super::ingerer_projet(db, id).await;
            }
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detecte_par_marqueurs() {
        let dir = std::env::temp_dir().join(format!("solo_scan_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("monprojet")).unwrap();
        std::fs::write(dir.join("monprojet/Cargo.toml"), "[package]").unwrap();
        std::fs::create_dir_all(dir.join("vide")).unwrap();

        assert_eq!(detecter_type(&dir.join("monprojet")).as_deref(), Some("rust"));
        assert!(est_projet(&dir.join("monprojet")));
        assert!(!est_projet(&dir.join("vide")));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Régression : depuis S5, le déclencheur refusait tout projet importé par
    /// le scan (« projet.uid est obligatoire ») — l'import échouait en entier.
    #[tokio::test]
    async fn l_import_donne_une_identite_et_ignore_le_deja_gere() {
        let db = crate::db::connect_test().await;
        let p = ImportProjet {
            nom: "scanne".into(),
            chemin: "/tmp/solo_scan_import".into(),
            type_projet: Some("node".into()),
        };

        assert_eq!(importer(&db, std::slice::from_ref(&p)).await.unwrap(), 1);
        // Même chemin une seconde fois : ignoré, pas une erreur.
        assert_eq!(importer(&db, std::slice::from_ref(&p)).await.unwrap(), 0);

        let (uid, source): (String, String) =
            sqlx::query_as("SELECT uid, source_detection FROM projet WHERE chemin = ?")
                .bind(&p.chemin)
                .fetch_one(&db)
                .await
                .unwrap();
        assert!(!uid.is_empty());
        assert_eq!(source, "scan");
    }
}
