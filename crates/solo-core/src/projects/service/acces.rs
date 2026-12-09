//! Ajouter un accès à `.solo/acces.md` : un bloc `::: acces` de plus, composé
//! ici (pur) et écrit par l'agent. Le fichier reste celui que Claude et la
//! personne éditent : on ajoute à la fin, on ne réécrit rien d'autre.
//!
//! Un accès ne porte **jamais** de valeur secrète : `secrets` nomme des clés du
//! coffre, les valeurs voyagent à part, scellées (`vault::sceau`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::notes::{code_depuis_titre, code_valide};
use crate::error::AppResult;

/// Ce que la personne décrit : une porte vers l'application ou ses données.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccesNouveau {
    /// Tiré du nom si absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    pub nom: String,
    /// `web`, `mobile`, `api`, `base`, `ssh`, `admin`, `stockage`, `bureau`…
    pub genre: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environnement: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adresse: Option<String>,
    /// Ce qu'il faut savoir pour entrer, hors secret : email admin, nom de la
    /// base, hébergeur…
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub champs: BTreeMap<String, String>,
    /// Clés du coffre (jamais leurs valeurs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secrets: Vec<String>,
    #[serde(default, skip_serializing)]
    pub description: Option<String>,
}

const ENTETE: &str = "---\ntitre: Accès\n---\n";

/// Les codes d'accès déjà présents dans le texte du fichier.
fn codes(texte: &str) -> Vec<String> {
    texte
        .lines()
        .filter_map(|l| l.trim().strip_prefix("code:"))
        .map(|c| c.trim().trim_matches('"').to_string())
        .collect()
}

/// Une clé de coffre : lettres, chiffres, `_` — ce qu'une variable
/// d'environnement accepte.
fn cle_valide(cle: &str) -> bool {
    !cle.is_empty() && cle.len() <= 64 && cle.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Le texte de `.solo/acces.md` avec l'accès ajouté, et le code qu'il a reçu.
pub fn ajouter(existant: Option<&str>, nouveau: &AccesNouveau) -> AppResult<(String, String)> {
    let nom = nouveau.nom.trim();
    if nom.is_empty() {
        return Err(anyhow::anyhow!("un accès a besoin d'un nom").into());
    }
    if nouveau.genre.trim().is_empty() {
        return Err(anyhow::anyhow!("un accès a besoin d'un genre (web, base, ssh…)").into());
    }
    if let Some(c) = nouveau.secrets.iter().find(|c| !cle_valide(c)) {
        return Err(anyhow::anyhow!("clé de coffre invalide : « {c} » (lettres, chiffres, _)").into());
    }
    let texte = existant.unwrap_or(ENTETE);
    let deja = codes(texte);
    let code = match nouveau.code.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) if !code_valide(c) => return Err(anyhow::anyhow!("code d'accès invalide : « {c} »").into()),
        Some(c) if deja.iter().any(|d| d == c) => {
            return Err(anyhow::anyhow!("un accès porte déjà le code « {c} »").into())
        }
        Some(c) => c.to_string(),
        None => code_depuis_titre(nom, &deja),
    };
    let props = AccesNouveau { code: Some(code.clone()), nom: nom.to_string(), ..nouveau.clone() };
    let yaml = serde_yaml::to_string(&props).map_err(anyhow::Error::from)?;
    let corps = nouveau.description.as_deref().map(str::trim).unwrap_or("");
    let mut sortie = texte.trim_end().to_string();
    sortie.push_str("\n\n::: acces\n---\n");
    sortie.push_str(&yaml);
    sortie.push_str("---\n");
    if !corps.is_empty() {
        sortie.push_str(corps);
        sortie.push('\n');
    }
    sortie.push_str(":::\n");
    Ok((sortie, code))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tms() -> AccesNouveau {
        AccesNouveau {
            nom: "TMS — production".into(),
            genre: "web".into(),
            environnement: Some("prod".into()),
            adresse: Some("https://ktl.fasogame.com".into()),
            champs: BTreeMap::from([("email admin".into(), "admin@exemple.com".into())]),
            secrets: vec!["TMS_ADMIN_PASSWORD".into()],
            description: Some("L'administration de TMS.".into()),
            ..Default::default()
        }
    }

    #[test]
    fn un_acces_s_ajoute_a_la_fin_et_se_relit() {
        let (texte, code) = ajouter(None, &tms()).unwrap();
        assert_eq!(code, "tms-production");
        assert!(texte.starts_with("---\ntitre: Accès"));
        let blocs = super::super::notes::apercu(&texte);
        let b = blocs.iter().find(|b| b.type_code == "acces").expect("le bloc se relit");
        assert_eq!(b.props["adresse"], "https://ktl.fasogame.com");
        assert_eq!(b.props["secrets"][0], "TMS_ADMIN_PASSWORD");
        assert_eq!(b.props["champs"]["email admin"], "admin@exemple.com");
        // Un second, même nom : un autre code, l'existant intact.
        let (texte2, code2) = ajouter(Some(&texte), &tms()).unwrap();
        assert_ne!(code2, code);
        assert!(texte2.starts_with(texte.trim_end()));
    }

    #[test]
    fn un_acces_refuse_ce_qui_ne_tient_pas() {
        assert!(ajouter(None, &AccesNouveau { nom: " ".into(), ..tms() }).is_err());
        assert!(ajouter(None, &AccesNouveau { secrets: vec!["mot de passe".into()], ..tms() }).is_err());
        let (texte, _) = ajouter(None, &AccesNouveau { code: Some("tms".into()), ..tms() }).unwrap();
        assert!(ajouter(Some(&texte), &AccesNouveau { code: Some("tms".into()), ..tms() }).is_err());
    }
}
