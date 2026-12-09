//! Squelette d'un projet géré, **reproduit fidèlement depuis des templates
//! éditables** (`crates/solo-core/templates/{solo,claude}`) : on recopie l'arborescence
//! et on **hydrate** les placeholders `{{…}}` avec les infos du projet. Faire
//! évoluer le contenu = éditer ces templates, pas le code.
//!
//! Ce n'est **pas** la régénération déterministe depuis la base (décision d'archi
//! #4) : c'est un simple **seed à la création**, à partir des infos saisies. Le
//! contenu seedé est ensuite ré-ingéré par le Context Engine. Aucune IA.

use std::fs;
use std::path::Path;

use include_dir::{include_dir, Dir, DirEntry};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;

/// Template du dossier `.solo/` (connaissance, cf. `.claude/design/solo-contract.md`)
/// embarqué depuis `crates/solo-core/templates/solo`.
static TPL_SOLO: Dir = include_dir!("$CARGO_MANIFEST_DIR/templates/solo");

/// Template du dossier `.claude/` embarqué depuis `crates/solo-core/templates/claude`.
/// Éditer ces fichiers fait évoluer le `.claude/` généré, sans toucher au code.
static TPL_CLAUDE: Dir = include_dir!("$CARGO_MANIFEST_DIR/templates/claude");

/// Présence des dossiers de guidage d'un projet (pour proposer l'initialisation).
#[derive(Debug, Serialize, PartialEq)]
pub struct EtatSquelette {
    pub solo: bool,
    pub claude: bool,
}

/// Indique si `.solo/` et `.claude/` existent déjà à la racine du projet.
pub fn squelette_existe(chemin: &str) -> EtatSquelette {
    let racine = Path::new(chemin);
    EtatSquelette {
        solo: racine.join(".solo").is_dir(),
        claude: racine.join(".claude").is_dir(),
    }
}

#[derive(Debug, Deserialize)]
pub struct CommandeSquelette {
    pub cmd: String,
    #[serde(default)]
    pub code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct InfosSquelette {
    pub nom: String,
    pub chemin: String,
    #[serde(rename = "type", default)]
    pub type_projet: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub commandes: Vec<CommandeSquelette>,
}

fn slug(nom: &str) -> String {
    nom.trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

/// YAML : valeur scalaire entre guillemets doubles, échappée.
fn yaml_str(v: &str) -> String {
    format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Rend le bloc YAML `commandes:` des CLI d'**initialisation** choisies à la
/// création (→ placeholder `{{commandes}}` de `script/scaffold.md`). À distinguer du
/// **lancement** (séquence de dev répétée) : une CLI s'exécute une fois pour
/// créer/installer le projet. Termine par un `\n` pour rester sur sa propre ligne.
fn rendre_commandes(cmds: &[CommandeSquelette]) -> String {
    if cmds.is_empty() {
        return "commandes: []\n".to_string();
    }
    let mut s = String::from("commandes:\n");
    for (n, c) in cmds.iter().enumerate() {
        let code = c
            .code
            .clone()
            .filter(|x| !x.is_empty())
            .unwrap_or_else(|| format!("cli-{}", n + 1));
        s.push_str(&format!(
            "  - code: {code}\n    cmd: {cmd}\n    role: init\n    type: projet\n    ordre: {ordre}\n",
            code = code,
            cmd = yaml_str(&c.cmd),
            ordre = n + 1
        ));
    }
    s
}

/// Remplace les placeholders `{{…}}` d'un fichier template par les infos projet.
fn hydrater(contenu: &str, i: &InfosSquelette) -> String {
    contenu
        .replace("{{nom}}", &i.nom)
        .replace("{{slug}}", &slug(&i.nom))
        .replace("{{type}}", i.type_projet.as_deref().unwrap_or("—"))
        .replace("{{chemin}}", &i.chemin)
        .replace("{{description}}", i.description.as_deref().unwrap_or(""))
        .replace("{{commandes}}", &rendre_commandes(&i.commandes))
}

/// Reproduit récursivement un dossier template embarqué dans `base`, en hydratant
/// les fichiers texte (placeholders) et en copiant tels quels les binaires.
/// N'écrase pas un fichier déjà présent.
fn ecrire_dir(dir: &Dir, base: &Path, i: &InfosSquelette) -> AppResult<()> {
    for entree in dir.entries() {
        match entree {
            DirEntry::Dir(d) => ecrire_dir(d, base, i)?,
            DirEntry::File(f) => {
                let dest = base.join(f.path());
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent).map_err(anyhow::Error::from)?;
                }
                if !dest.exists() {
                    match f.contents_utf8() {
                        Some(txt) => {
                            fs::write(&dest, hydrater(txt, i)).map_err(anyhow::Error::from)?
                        }
                        None => fs::write(&dest, f.contents()).map_err(anyhow::Error::from)?,
                    }
                }
            }
        }
    }
    Ok(())
}

/// Reproduit les dossiers de guidage depuis les templates (hydratés). `cible`
/// choisit lequel générer : `Some("solo")`, `Some("claude")`, ou `None` = les deux.
/// N'écrase pas les fichiers déjà présents (`ecrire_dir`).
pub fn generer_squelette(infos: &InfosSquelette, cible: Option<&str>) -> AppResult<()> {
    let racine = Path::new(&infos.chemin);
    let faire_solo = cible != Some("claude");
    let faire_claude = cible != Some("solo");

    if faire_solo {
        // `.solo/` : reproduit le template `crates/solo-core/templates/solo` (hydraté).
        let solo = racine.join(".solo");
        fs::create_dir_all(&solo).map_err(anyhow::Error::from)?;
        ecrire_dir(&TPL_SOLO, &solo, infos)?;
        // Dossiers-collection / assets vides : pas de fichier template à recopier,
        // donc créés à la main (les dossiers vides ne sont pas embarqués par include_dir).
        for d in ["db/backup", "activite", "audit", "test", "assets"] {
            fs::create_dir_all(solo.join(d)).map_err(anyhow::Error::from)?;
        }
    }

    if faire_claude {
        // `.claude/` : reproduit le template `crates/solo-core/templates/claude` (hydraté)
        // → faire évoluer le `.claude/` = éditer ces fichiers, pas le code.
        let claude = racine.join(".claude");
        fs::create_dir_all(&claude).map_err(anyhow::Error::from)?;
        ecrire_dir(&TPL_CLAUDE, &claude, infos)?;
    }

    Ok(())
}

/* ── Mise à jour des gabarits d'un projet existant ─────────────────────────
 *
 * `generer_squelette` n'écrit que ce qui manque : un projet créé il y a un mois
 * garde les commandes de son mois. La mise à jour **remplace** les fichiers de
 * `.claude/` qui viennent des gabarits, et seulement eux :
 *  - `.solo/` n'est jamais touché — c'est la connaissance du projet, pas un
 *    gabarit ; une fiche à l'ancien format reste lisible ;
 *  - un fichier de `.claude/` qui n'est pas un gabarit (une commande propre au
 *    projet, `settings.json`…) n'est jamais touché non plus.
 * Puis elle laisse à Claude une note dans `.claude/rules/`, que Claude Code
 * charge à chaque session : ces fichiers ont changé, et pourquoi.
 */

/// Ce qu'une mise à jour des gabarits fait, ou ferait, d'un fichier de `.claude/`.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EtatGabarit {
    /// Absent du projet : il sera écrit.
    Ajoute,
    /// Présent, mais différent du gabarit actuel : il sera remplacé.
    Remplace,
    /// Déjà à jour.
    Identique,
}

/// Un fichier de gabarit, chemin relatif à `.claude/` (séparateur `/`).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FichierGabarit {
    pub chemin: String,
    pub etat: EtatGabarit,
}

/// La note laissée à Claude, relative à `.claude/`. Hors des gabarits : la
/// mise à jour suivante ne la compte ni comme ajoutée ni comme remplacée.
pub const NOTE_MISE_A_JOUR: &str = "rules/solo-mise-a-jour.md";

fn collecter<'a>(dir: &'a Dir<'a>, out: &mut Vec<&'a include_dir::File<'a>>) {
    for entree in dir.entries() {
        match entree {
            DirEntry::Dir(d) => collecter(d, out),
            DirEntry::File(f) => out.push(f),
        }
    }
}

/// Le contenu qu'un gabarit donne pour ce projet (hydraté s'il est du texte).
fn attendu(f: &include_dir::File, i: &InfosSquelette) -> Vec<u8> {
    match f.contents_utf8() {
        Some(txt) => hydrater(txt, i).into_bytes(),
        None => f.contents().to_vec(),
    }
}

/// Les fins de ligne ne font pas une différence : un dépôt cloné sous Windows
/// les convertit sans que le contenu ait changé.
fn sans_cr(octets: &[u8]) -> Vec<u8> {
    octets.iter().copied().filter(|&o| o != b'\r').collect()
}

fn dossier_claude(infos: &InfosSquelette) -> AppResult<std::path::PathBuf> {
    let racine = Path::new(&infos.chemin);
    if !racine.is_dir() {
        return Err(anyhow::anyhow!("dossier du projet introuvable : {}", infos.chemin).into());
    }
    Ok(racine.join(".claude"))
}

/// Ce que la mise à jour ferait, fichier par fichier, sans rien écrire.
pub fn comparer_gabarits_claude(infos: &InfosSquelette) -> AppResult<Vec<FichierGabarit>> {
    let base = dossier_claude(infos)?;
    let mut fichiers = Vec::new();
    collecter(&TPL_CLAUDE, &mut fichiers);
    let mut plan: Vec<FichierGabarit> = fichiers
        .into_iter()
        .map(|f| {
            let etat = match fs::read(base.join(f.path())) {
                Err(_) => EtatGabarit::Ajoute,
                Ok(actuel) if sans_cr(&actuel) == sans_cr(&attendu(f, infos)) => {
                    EtatGabarit::Identique
                }
                Ok(_) => EtatGabarit::Remplace,
            };
            FichierGabarit {
                chemin: f.path().to_string_lossy().replace('\\', "/"),
                etat,
            }
        })
        .collect();
    plan.sort_by(|a, b| a.chemin.cmp(&b.chemin));
    Ok(plan)
}

/// Remplace les fichiers de `.claude/` qui diffèrent des gabarits actuels,
/// ajoute ceux qui manquent, et laisse la note à Claude. `quand` est fourni
/// par l'appelant : le cœur n'a pas d'horloge.
///
/// Rend le plan appliqué. Rien à faire → rien n'est écrit, pas même la note.
pub fn mettre_a_jour_gabarits_claude(
    infos: &InfosSquelette,
    quand: &str,
) -> AppResult<Vec<FichierGabarit>> {
    let base = dossier_claude(infos)?;
    let plan = comparer_gabarits_claude(infos)?;
    let changes: Vec<&FichierGabarit> =
        plan.iter().filter(|f| f.etat != EtatGabarit::Identique).collect();
    if changes.is_empty() {
        return Ok(plan);
    }
    let mut fichiers = Vec::new();
    collecter(&TPL_CLAUDE, &mut fichiers);
    for f in fichiers {
        let chemin = f.path().to_string_lossy().replace('\\', "/");
        if !changes.iter().any(|c| c.chemin == chemin) {
            continue;
        }
        let dest = base.join(f.path());
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(anyhow::Error::from)?;
        }
        fs::write(&dest, attendu(f, infos)).map_err(anyhow::Error::from)?;
    }
    let note = base.join(NOTE_MISE_A_JOUR);
    if let Some(parent) = note.parent() {
        fs::create_dir_all(parent).map_err(anyhow::Error::from)?;
    }
    fs::write(&note, note_mise_a_jour(quand, &changes)).map_err(anyhow::Error::from)?;
    Ok(plan)
}

/// Les infos d'hydratation, lues en base : le projet tel qu'il est aujourd'hui,
/// pas tel qu'il a été saisi à sa création.
async fn infos_projet(db: &crate::db::Db, projet_id: i64) -> AppResult<InfosSquelette> {
    let p = super::obtenir_projet(db, projet_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("projet {projet_id} introuvable"))?;
    Ok(InfosSquelette {
        nom: p.nom,
        chemin: p.chemin,
        type_projet: p.type_projet,
        description: p.description,
        commandes: Vec::new(),
    })
}

/// [`comparer_gabarits_claude`] pour un projet en base.
pub async fn comparer_gabarits_projet(
    db: &crate::db::Db,
    projet_id: i64,
) -> AppResult<Vec<FichierGabarit>> {
    comparer_gabarits_claude(&infos_projet(db, projet_id).await?)
}

/// [`mettre_a_jour_gabarits_claude`] pour un projet en base. L'heure de la note
/// est lue au magasin, comme partout ailleurs : le cœur n'a pas d'horloge (S37).
pub async fn mettre_a_jour_gabarits_projet(
    db: &crate::db::Db,
    projet_id: i64,
) -> AppResult<Vec<FichierGabarit>> {
    let infos = infos_projet(db, projet_id).await?;
    let quand: String =
        sqlx::query_scalar("SELECT strftime('%Y-%m-%d %H:%M', 'now', 'localtime')")
            .fetch_one(db)
            .await?;
    mettre_a_jour_gabarits_claude(&infos, &quand)
}

/// La note pour Claude : ce qui a changé, et ce que ça veut dire pour lui.
fn note_mise_a_jour(quand: &str, changes: &[&FichierGabarit]) -> String {
    let liste = |etat: EtatGabarit| {
        changes
            .iter()
            .filter(|f| f.etat == etat)
            .map(|f| format!("- `.claude/{}`\n", f.chemin))
            .collect::<String>()
    };
    let (remplaces, ajoutes) = (liste(EtatGabarit::Remplace), liste(EtatGabarit::Ajoute));
    let mut s = format!(
        "# Mise à jour des gabarits Solo — {quand}\n\n\
         Solo vient de remplacer des fichiers de `.claude/` par la version actuelle de \
         ses gabarits. **Ce sont des mises à jour de Solo, pas des modifications du \
         projet** : ne les présente pas comme un travail fait sur le code, et ne les \
         annule pas.\n\n"
    );
    if !remplaces.is_empty() {
        s.push_str(&format!("## Remplacés\n\n{remplaces}\n"));
    }
    if !ajoutes.is_empty() {
        s.push_str(&format!("## Ajoutés\n\n{ajoutes}\n"));
    }
    s.push_str(
        "## Ce que ça change pour toi\n\n\
         - **Relis une commande avant de l'exécuter** : son format de sortie a pu changer \
         depuis ta dernière session.\n\
         - **`.solo/` n'a pas été touché.** Un fichier écrit avec l'ancienne version d'une \
         commande reste valide ; il passe au nouveau format la prochaine fois que la \
         commande qui l'écrit est lancée (`/solo-maj` les reprend tous si on te le demande). \
         Ne les réécris pas de ton propre chef.\n\
         - **Ne modifie pas ces fichiers dans le projet** : la mise à jour suivante les \
         remplacera. Une convention propre au projet va dans le `CLAUDE.md` racine ou \
         dans un autre fichier de `.claude/rules/`.\n\
         - Ce fichier est réécrit à chaque mise à jour des gabarits.\n",
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn infos_test(dir: &std::path::Path) -> InfosSquelette {
        InfosSquelette {
            nom: "Projet Maj".into(),
            chemin: dir.to_string_lossy().to_string(),
            type_projet: Some("web".into()),
            description: Some("Un projet à mettre à jour".into()),
            commandes: vec![],
        }
    }

    /// La mise à jour remplace ce qui a dérivé, ajoute ce qui manque, laisse
    /// `.solo/` et les fichiers propres au projet, et le dit à Claude.
    #[test]
    fn la_maj_remplace_les_gabarits_de_claude_et_rien_d_autre() {
        let dir = std::env::temp_dir().join(format!("solo_maj_gab_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let infos = infos_test(&dir);
        generer_squelette(&infos, None).unwrap();

        let plan = comparer_gabarits_claude(&infos).unwrap();
        assert!(!plan.is_empty());
        assert!(plan.iter().all(|f| f.etat == EtatGabarit::Identique), "{plan:?}");

        // Un projet resté à d'anciens gabarits : une commande modifiée, une
        // absente, une fiche écrite par le projet, une commande à lui.
        let claude = dir.join(".claude");
        std::fs::write(claude.join("commands/solo-fiche.md"), "ancienne version").unwrap();
        std::fs::remove_file(claude.join("commands/solo-mct.md")).unwrap();
        std::fs::write(dir.join(".solo/fiche.md"), "la fiche du projet").unwrap();
        std::fs::write(claude.join("commands/a-moi.md"), "commande du projet").unwrap();
        // Des fins de ligne Windows ne font pas une différence.
        let regles = claude.join("rules/solo.md");
        let crlf = std::fs::read_to_string(&regles).unwrap().replace('\n', "\r\n");
        std::fs::write(&regles, crlf).unwrap();

        let etat = |plan: &[FichierGabarit], c: &str| {
            plan.iter().find(|f| f.chemin == c).map(|f| f.etat)
        };
        let plan = comparer_gabarits_claude(&infos).unwrap();
        assert_eq!(etat(&plan, "commands/solo-fiche.md"), Some(EtatGabarit::Remplace));
        assert_eq!(etat(&plan, "commands/solo-mct.md"), Some(EtatGabarit::Ajoute));
        assert_eq!(etat(&plan, "rules/solo.md"), Some(EtatGabarit::Identique));
        assert_eq!(etat(&plan, "commands/a-moi.md"), None, "pas un gabarit");

        mettre_a_jour_gabarits_claude(&infos, "2026-12-03 15:00").unwrap();

        let fiche_cmd = std::fs::read_to_string(claude.join("commands/solo-fiche.md")).unwrap();
        assert!(fiche_cmd.contains(".solo/fiche.md"));
        assert!(claude.join("commands/solo-mct.md").is_file());
        assert_eq!(std::fs::read_to_string(dir.join(".solo/fiche.md")).unwrap(), "la fiche du projet");
        assert_eq!(
            std::fs::read_to_string(claude.join("commands/a-moi.md")).unwrap(),
            "commande du projet"
        );
        // `.claude/CLAUDE.md` est hydraté, comme à la création.
        let md = std::fs::read_to_string(claude.join("CLAUDE.md")).unwrap();
        assert!(md.contains("Projet Maj") && !md.contains("{{nom}}"));

        let note = std::fs::read_to_string(claude.join(NOTE_MISE_A_JOUR)).unwrap();
        assert!(note.contains("2026-12-03 15:00"));
        assert!(note.contains("mises à jour de Solo"));
        assert!(note.contains("## Remplacés\n\n- `.claude/commands/solo-fiche.md`"));
        assert!(note.contains("## Ajoutés\n\n- `.claude/commands/solo-mct.md`"));
        assert!(!note.contains("rules/solo.md`"), "un fichier identique n'est pas cité");

        // Après coup, tout est à jour — la note n'est pas un gabarit.
        let plan = comparer_gabarits_claude(&infos).unwrap();
        assert!(plan.iter().all(|f| f.etat == EtatGabarit::Identique), "{plan:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Rien à faire : rien n'est écrit, pas même la note.
    #[test]
    fn une_maj_sans_changement_n_ecrit_rien() {
        let dir = std::env::temp_dir().join(format!("solo_maj_rien_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let infos = infos_test(&dir);
        generer_squelette(&infos, None).unwrap();
        mettre_a_jour_gabarits_claude(&infos, "2026-12-03").unwrap();
        assert!(!dir.join(".claude").join(NOTE_MISE_A_JOUR).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un chemin de projet disparu n'invente pas un `.claude/` ailleurs.
    #[test]
    fn une_maj_refuse_un_dossier_absent() {
        let dir = std::env::temp_dir().join(format!("solo_maj_absent_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(comparer_gabarits_claude(&infos_test(&dir)).is_err());
        assert!(mettre_a_jour_gabarits_claude(&infos_test(&dir), "x").is_err());
        assert!(!dir.exists());
    }

    #[test]
    fn genere_arbo_et_seede_le_lancement() {
        let dir = std::env::temp_dir().join(format!("solo_scaf_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let infos = InfosSquelette {
            nom: "Mon Projet".into(),
            chemin: dir.to_string_lossy().to_string(),
            type_projet: Some("web".into()),
            description: Some("Un projet de test".into()),
            commandes: vec![CommandeSquelette {
                cmd: "npm run dev".into(),
                code: Some("web".into()),
            }],
        };
        generer_squelette(&infos, None).unwrap();

        assert!(dir.join(".solo/fiche.md").is_file());
        assert!(dir.join(".solo/stack/technologie.md").is_file());
        assert!(dir.join(".solo/activite").is_dir());
        assert!(dir.join(".claude/CLAUDE.md").is_file());
        assert!(dir.join(".claude/rules/solo.md").is_file());
        // CLAUDE.md hydraté avec le nom du projet (placeholder remplacé).
        let claude_md = std::fs::read_to_string(dir.join(".claude/CLAUDE.md")).unwrap();
        assert!(claude_md.contains("Mon Projet"));
        assert!(!claude_md.contains("{{nom}}"));

        // La CLI d'init va dans le scaffold ; lancement.md reste vide (distinction).
        let cli = std::fs::read_to_string(dir.join(".solo/script/scaffold.md")).unwrap();
        assert!(cli.contains("npm run dev"));
        assert!(cli.contains("code: web"));
        let lancement = std::fs::read_to_string(dir.join(".solo/script/lancement.md")).unwrap();
        assert!(lancement.contains("commandes: []"));

        // Squelette détecté comme présent.
        assert_eq!(
            squelette_existe(&infos.chemin),
            EtatSquelette { solo: true, claude: true }
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
