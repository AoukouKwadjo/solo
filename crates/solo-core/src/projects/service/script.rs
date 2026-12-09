//! Ajouter des commandes à un script `.solo/script/<nom>.md` : une séquence
//! neuve, ou des étapes de plus au bout d'une séquence existante. Composé ici
//! (pur), écrit par l'agent.
//!
//! Le fichier garde sa forme : seul le front-matter est relu et réécrit (la
//! liste `commandes` s'allonge), le texte qui suit ne bouge pas d'un caractère.

use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};

use super::notes::{code_depuis_titre, code_valide};
use crate::error::AppResult;

/// Une étape : ce qu'elle lance, et ce qui dit qu'elle tourne déjà.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CommandeNouvelle {
    pub label: String,
    pub cmd: String,
    /// Lancée par « Lancer » (sinon : à la demande).
    #[serde(default)]
    pub auto: bool,
    /// Sous-dossier du projet où la lancer.
    #[serde(default)]
    pub cwd: Option<String>,
    /// La commande de vérification (`check.cmd`) : si elle répond, l'étape est
    /// sautée.
    #[serde(default)]
    pub check: Option<String>,
    /// Ce que la vérification doit contenir (`check.attendu`).
    #[serde(default)]
    pub attendu: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScriptNouveau {
    /// Le nom du fichier : `lancement`, `build`, `deploiement`…
    pub nom: String,
    pub commandes: Vec<CommandeNouvelle>,
    /// Le texte sous le front-matter, pour une séquence neuve seulement.
    #[serde(default)]
    pub description: Option<String>,
}

/// Le nom de fichier d'un script, vérifié : il devient un chemin.
pub fn nom_script(nom: &str) -> AppResult<&str> {
    let nom = nom.trim();
    if !code_valide(nom) {
        return Err(anyhow::anyhow!(
            "nom de script invalide : « {nom} » (minuscules, chiffres, tirets — il devient le nom du fichier)"
        )
        .into());
    }
    Ok(nom)
}

/// Sépare `---\n<yaml>\n---\n<reste>` ; `None` si le texte n'a pas de front-matter.
fn decouper(texte: &str) -> Option<(&str, &str)> {
    let reste = texte.strip_prefix("---\n")?;
    let fin = reste.find("\n---")?;
    let apres = &reste[fin + 4..];
    let apres = apres.strip_prefix('\n').unwrap_or(apres);
    Some((&reste[..fin], apres))
}

fn texte_de(v: &Value) -> Option<&str> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty())
}

/// Le texte du script avec les étapes ajoutées au bout, et le nombre ajouté.
pub fn ajouter(existant: Option<&str>, nouveau: &ScriptNouveau) -> AppResult<(String, usize)> {
    nom_script(&nouveau.nom)?;
    let utiles: Vec<&CommandeNouvelle> =
        nouveau.commandes.iter().filter(|c| !c.cmd.trim().is_empty()).collect();
    if utiles.is_empty() {
        return Err(anyhow::anyhow!("un script a besoin d'au moins une commande").into());
    }

    let texte = existant.map(|t| t.replace("\r\n", "\n"));
    let (mut entete, corps) = match texte.as_deref() {
        None => (Mapping::new(), nouveau.description.as_deref().map(str::trim).unwrap_or("").to_string()),
        Some(t) => match decouper(t) {
            Some((yaml, corps)) => {
                let v: Value = serde_yaml::from_str(yaml).map_err(|e| {
                    anyhow::anyhow!("le front-matter du script ne se lit pas ({e}) : corrige-le d'abord")
                })?;
                let m = match v {
                    Value::Mapping(m) => m,
                    Value::Null => Mapping::new(),
                    _ => return Err(anyhow::anyhow!("le front-matter du script n'est pas une table").into()),
                };
                (m, corps.to_string())
            }
            // Un script sans front-matter : son texte devient le corps.
            None => (Mapping::new(), t.to_string()),
        },
    };

    let cle = Value::from("commandes");
    let mut liste = match entete.remove(&cle) {
        Some(Value::Sequence(s)) => s,
        None | Some(Value::Null) => Vec::new(),
        Some(_) => return Err(anyhow::anyhow!("`commandes` n'est pas une liste dans ce script").into()),
    };
    let mut codes: Vec<String> =
        liste.iter().filter_map(|c| c.get("code").and_then(texte_de).map(String::from)).collect();
    let mut ordre = liste.iter().filter_map(|c| c.get("ordre").and_then(Value::as_i64)).max().unwrap_or(0);

    for c in &utiles {
        let label = c.label.trim();
        let label = if label.is_empty() { c.cmd.trim() } else { label };
        let code = code_depuis_titre(label, &codes);
        codes.push(code.clone());
        ordre += 1;
        let mut m = Mapping::new();
        m.insert("code".into(), code.into());
        m.insert("label".into(), label.into());
        m.insert("cmd".into(), c.cmd.trim().into());
        if let Some(cwd) = c.cwd.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            m.insert("cwd".into(), cwd.into());
        }
        if let Some(check) = c.check.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let mut v = Mapping::new();
            v.insert("cmd".into(), check.into());
            if let Some(a) = c.attendu.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                v.insert("attendu".into(), a.into());
            }
            m.insert("check".into(), Value::Mapping(v));
        }
        m.insert("auto".into(), c.auto.into());
        m.insert("ordre".into(), ordre.into());
        liste.push(Value::Mapping(m));
    }
    entete.insert(cle, Value::Sequence(liste));

    let yaml = serde_yaml::to_string(&Value::Mapping(entete)).map_err(anyhow::Error::from)?;
    let mut sortie = format!("---\n{yaml}---\n");
    if !corps.trim().is_empty() {
        if existant.is_none() {
            sortie.push('\n');
        }
        sortie.push_str(&corps);
        if !sortie.ends_with('\n') {
            sortie.push('\n');
        }
    }
    Ok((sortie, utiles.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn etape(label: &str, cmd: &str) -> CommandeNouvelle {
        CommandeNouvelle { label: label.into(), cmd: cmd.into(), auto: true, ..Default::default() }
    }

    fn commandes(texte: &str) -> Vec<Value> {
        let (yaml, _) = decouper(texte).expect("front-matter");
        let v: Value = serde_yaml::from_str(yaml).unwrap();
        v["commandes"].as_sequence().unwrap().clone()
    }

    #[test]
    fn une_sequence_neuve_se_compose_et_se_relit() {
        let s = ScriptNouveau {
            nom: "deploiement".into(),
            commandes: vec![
                CommandeNouvelle {
                    check: Some("curl -s localhost:8000".into()),
                    attendu: Some("ok".into()),
                    ..etape("Serveur", "php artisan serve")
                },
                etape("", "npm run build"),
            ],
            description: Some("Mise en ligne.".into()),
        };
        let (texte, n) = ajouter(None, &s).unwrap();
        assert_eq!(n, 2);
        let c = commandes(&texte);
        assert_eq!(c[0]["code"], "serveur");
        assert_eq!(c[0]["check"]["attendu"], "ok");
        assert_eq!(c[1]["label"], "npm run build", "sans libellé, la commande en tient lieu");
        assert_eq!(c[1]["ordre"], 2);
        assert!(texte.ends_with("\nMise en ligne.\n"));
    }

    #[test]
    fn une_etape_s_ajoute_au_bout_et_le_texte_ne_bouge_pas() {
        let existant = "---\ntitre: Lancement\ncommandes:\n  - code: vs-code\n    label: VS Code\n    cmd: \"code .\"\n    auto: true\n    ordre: 4\n---\n\nLe texte, **tel quel**.\n";
        let s = ScriptNouveau { nom: "lancement".into(), commandes: vec![etape("VS Code", "code -n .")], description: None };
        let (texte, _) = ajouter(Some(&existant.replace('\n', "\r\n")), &s).unwrap();
        let c = commandes(&texte);
        assert_eq!(c.len(), 2);
        assert_eq!(c[1]["code"], "vs-code-2", "un code unique dans le fichier");
        assert_eq!(c[1]["ordre"], 5, "à la suite de l'ordre le plus grand");
        assert!(texte.contains("titre: Lancement"));
        assert!(texte.ends_with("---\n\nLe texte, **tel quel**.\n"), "{texte}");
    }

    #[test]
    fn les_refus_disent_quoi_faire() {
        let s = |nom: &str, cmd: &str| ScriptNouveau { nom: nom.into(), commandes: vec![etape("x", cmd)], description: None };
        assert!(ajouter(None, &s("../hors", "ls")).is_err(), "un nom qui sort du dossier");
        assert!(ajouter(None, &s("Build", "ls")).is_err());
        assert!(ajouter(None, &s("build", "  ")).is_err(), "aucune commande");
        assert!(ajouter(Some("---\ncommandes: [\n---\n"), &s("build", "ls")).is_err(), "front-matter illisible");
    }
}
