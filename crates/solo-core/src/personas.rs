//! Lire un **rapport de personas** — un document markdown écrit par Claude après
//! une collecte terrain — et en tirer des fiches structurées.
//!
//! ## Pourquoi un analyseur, et pas un format à part
//!
//! Les personas existent déjà, dans les projets gérés, sous la forme que le
//! développeur a validée : `reports/Personas transport routier Afrique Ouest.md`
//! (TMS), `reports/personas-siga.md` (SIGA). Ils sont réutilisés **sans en
//! changer un mot** pour juger l'application — les réécrire dans un format
//! propre à Solo les trahirait, et en garder deux copies ferait diverger l'une.
//!
//! Donc Solo lit le rapport tel qu'il est (par référence, décision 7) et en
//! reconnaît la structure, qui est stable d'un rapport à l'autre :
//!
//! - un titre `#`, puis une introduction ;
//! - des sections `##` de contexte (règle de construction, couverture, biais…) ;
//! - des fiches dont le titre commence par un code `P<n>` suivi d'un tiret :
//!   `### P1 — Boukary, propriétaire-chauffeur…` ou
//!   `#### P1 — Awa, l'éleveuse de volailles du village · preuve A`.
//!
//! La même fonction lit un fichier `.solo/personas/<corpus>.md` écrit par
//! `/solo-personas` : c'est le même plan, à un autre endroit.
//!
//! ## Ce que l'analyseur ne fait pas
//!
//! Il ne juge rien, ne complète rien, ne devine aucun champ absent. Une fiche
//! sans niveau de preuve a `preuve: None` — pas « B par défaut ».
//!
//! Fonction pure : aucun accès disque. C'est l'agent qui trouve et lit les
//! fichiers (`s37_coeur_portable`).

use serde::Serialize;

/// Une paire « champ : contenu » d'une fiche — ligne de tableau
/// `| Objectifs | … |` ou puce `- **Douleurs** : …`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Champ {
    pub cle: String,
    pub valeur: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FichePersona {
    /// `P1`, `P12`… — stable : les analyses citent les personas par ce code.
    pub code: String,
    pub nom: String,
    pub role: String,
    /// Niveau de preuve déclaré (`A`, `B`, `C`), s'il l'est.
    pub preuve: Option<String>,
    /// Mention entre parenthèses en fin de titre (« persona à faible base de
    /// preuves »). Rendue telle quelle : c'est un avertissement du rapport.
    pub note: Option<String>,
    /// Le titre de regroupement sous lequel la fiche est rangée, s'il y en a
    /// un (« Élevage familial et pastoral »).
    pub groupe: Option<String>,
    /// Une phrase : « En une phrase » si la fiche en a une, sinon la première
    /// phrase de prose.
    pub resume: String,
    pub champs: Vec<Champ>,
    pub citations: Vec<String>,
    /// Le texte complet de la fiche, en markdown, sans son titre.
    pub corps: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Section {
    pub titre: String,
    pub corps: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RapportPersonas {
    pub titre: String,
    /// Ce qui précède la première section `##`.
    pub chapo: String,
    pub fiches: Vec<FichePersona>,
    /// Les sections `##` qui ne contiennent aucune fiche : le contexte du
    /// rapport (échantillon, couverture, biais, validation…).
    pub sections: Vec<Section>,
}

/// Un nom de fichier qui annonce un rapport de personas — même règle que le
/// skill `analyse-personas` (`reports/*ersona*`) : on ne lit pas le contenu
/// de tous les markdown d'un projet pour le savoir.
pub fn est_rapport_personas(nom_fichier: &str) -> bool {
    let nom = nom_fichier.to_lowercase();
    nom.ends_with(".md") && nom.contains("persona")
}

struct Titre<'a> {
    ligne: usize,
    niveau: usize,
    texte: &'a str,
}

/// Lit un rapport de personas.
pub fn analyser(texte: &str) -> RapportPersonas {
    let lignes: Vec<&str> = sans_entete(texte).lines().collect();
    let titres = titres(&lignes);

    let titre = titres
        .iter()
        .find(|t| t.niveau == 1)
        .map(|t| t.texte.trim().to_string())
        .unwrap_or_default();

    let debut_chapo = titres
        .iter()
        .find(|t| t.niveau == 1)
        .map(|t| t.ligne + 1)
        .unwrap_or(0);
    let fin_chapo = titres
        .iter()
        .find(|t| t.niveau >= 2)
        .map(|t| t.ligne)
        .unwrap_or(lignes.len());
    let chapo = if debut_chapo < fin_chapo {
        joindre(&lignes[debut_chapo..fin_chapo])
    } else {
        String::new()
    };

    let mut fiches = Vec::new();
    for (i, t) in titres.iter().enumerate() {
        let Some((code, reste)) = titre_de_fiche(t.texte) else {
            continue;
        };
        let fin = titres[i + 1..]
            .iter()
            .find(|s| s.niveau <= t.niveau)
            .map(|s| s.ligne)
            .unwrap_or(lignes.len());
        let corps = joindre(&lignes[t.ligne + 1..fin]);

        // Le groupe : le titre parent le plus proche, s'il est plus fin qu'une
        // section `##` — une section `##` est le chapitre « les fiches », pas
        // un regroupement.
        let groupe = titres[..i]
            .iter()
            .rev()
            .find(|s| s.niveau < t.niveau)
            .filter(|s| s.niveau >= 3 && titre_de_fiche(s.texte).is_none())
            .map(|s| s.texte.trim().to_string());

        let (identite, preuve, note) = decouper_titre(reste);
        let (nom, role) = nom_et_role(&identite);
        let champs = champs(&corps);
        fiches.push(FichePersona {
            code,
            nom,
            role,
            preuve,
            note,
            groupe,
            resume: resume(&corps, &champs),
            citations: citations(&corps),
            champs,
            corps,
        });
    }

    let mut sections = Vec::new();
    for (i, t) in titres.iter().enumerate() {
        if t.niveau != 2 {
            continue;
        }
        let fin_idx = titres[i + 1..]
            .iter()
            .position(|s| s.niveau <= 2)
            .map(|p| i + 1 + p)
            .unwrap_or(titres.len());
        let contient_fiche = titres[i + 1..fin_idx]
            .iter()
            .any(|s| titre_de_fiche(s.texte).is_some());
        if contient_fiche {
            continue;
        }
        let fin = titres.get(fin_idx).map(|s| s.ligne).unwrap_or(lignes.len());
        sections.push(Section {
            titre: t.texte.trim().to_string(),
            corps: joindre(&lignes[t.ligne + 1..fin]),
        });
    }

    RapportPersonas {
        titre,
        chapo,
        fiches,
        sections,
    }
}

/// Retire un front-matter YAML de tête : un fichier lu sur disque en a un, un
/// élément ingéré non (l'ingestion l'a déjà rangé dans `props`).
fn sans_entete(texte: &str) -> &str {
    let t = texte.trim_start_matches('\u{feff}');
    let Some(reste) = t.strip_prefix("---") else {
        return t;
    };
    if !reste.starts_with('\n') && !reste.starts_with("\r\n") {
        return t;
    }
    match reste.find("\n---") {
        Some(fin) => {
            let apres = &reste[fin + 4..];
            apres.split_once('\n').map(|(_, r)| r).unwrap_or("")
        }
        None => t,
    }
}

/// Les titres markdown hors blocs de code.
fn titres<'a>(lignes: &[&'a str]) -> Vec<Titre<'a>> {
    let mut dans_code = false;
    let mut v = Vec::new();
    for (i, l) in lignes.iter().enumerate() {
        let t = l.trim_start();
        if t.starts_with("```") {
            dans_code = !dans_code;
            continue;
        }
        if dans_code {
            continue;
        }
        let niveau = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&niveau) && t[niveau..].starts_with(' ') {
            v.push(Titre {
                ligne: i,
                niveau,
                texte: t[niveau..].trim(),
            });
        }
    }
    v
}

/// `P1 — Awa, …` → `("P1", "Awa, …")`. Accepte le tiret cadratin, demi-cadratin
/// ou simple, ainsi que les deux-points.
fn titre_de_fiche(texte: &str) -> Option<(String, &str)> {
    let t = texte.trim();
    let mut car = t.char_indices();
    match car.next() {
        Some((_, 'P')) => {}
        _ => return None,
    }
    let chiffres_fin = t[1..]
        .char_indices()
        .find(|(_, c)| !c.is_ascii_digit())
        .map(|(i, _)| i + 1)
        .unwrap_or(t.len());
    if chiffres_fin == 1 {
        return None;
    }
    let code = t[..chiffres_fin].to_string();
    let reste = t[chiffres_fin..].trim_start();
    let reste = ["—", "–", "-", ":"]
        .iter()
        .find_map(|sep| reste.strip_prefix(sep))?;
    Some((code, reste.trim()))
}

/// `Awa, l'éleveuse · preuve A` → identité, preuve, note.
fn decouper_titre(reste: &str) -> (String, Option<String>, Option<String>) {
    let mut morceaux = reste.split(" · ");
    let mut identite = morceaux.next().unwrap_or("").trim().to_string();
    let mut preuve = None;
    for m in morceaux {
        let m = m.trim();
        if let Some(p) = m
            .strip_prefix("preuve")
            .or_else(|| m.strip_prefix("Preuve"))
        {
            preuve = Some(p.trim().trim_start_matches(':').trim().to_string());
        }
    }
    // Une parenthèse finale n'est une note que si elle parle de la preuve
    // (« persona à faible base de preuves ») : « (citernes, vrac minier) »
    // précise le rôle, et doit y rester.
    let mut note = None;
    if identite.ends_with(')') {
        if let Some(ouv) = identite.rfind('(') {
            let dedans = identite[ouv + 1..identite.len() - 1].trim().to_string();
            if dedans.to_lowercase().contains("preuve") {
                note = Some(dedans);
                identite = identite[..ouv].trim().to_string();
            }
        }
    }
    (identite, preuve, note)
}

/// Le nom s'arrête à la première virgule ou au premier « : », selon ce qui
/// vient d'abord : « Le client chargeur : acheteur logistique, SONABHY… ».
fn nom_et_role(identite: &str) -> (String, String) {
    let virgule = identite.find(", ");
    let deux_points = identite.find(" : ");
    let coupe = match (virgule, deux_points) {
        (Some(v), Some(d)) if d < v => Some((d, 3)),
        (Some(v), _) => Some((v, 2)),
        (None, Some(d)) => Some((d, 3)),
        (None, None) => None,
    };
    match coupe {
        Some((i, l)) => (
            identite[..i].trim().to_string(),
            identite[i + l..].trim().to_string(),
        ),
        None => (identite.trim().to_string(), String::new()),
    }
}

/// Les champs d'une fiche : lignes de tableau à deux colonnes, puis puces
/// `- **Champ** : valeur` (les sous-puces rejoignent la valeur précédente).
fn champs(corps: &str) -> Vec<Champ> {
    let mut v: Vec<Champ> = Vec::new();
    let mut puce_ouverte = false;
    for l in corps.lines() {
        let t = l.trim();
        if t.starts_with('|') {
            puce_ouverte = false;
            let cellules: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
            if cellules.len() < 2 {
                continue;
            }
            let (cle, valeur) = (cellules[0], cellules[1..].join(" | "));
            let separateur = cle.chars().all(|c| c == '-' || c == ':') && !cle.is_empty();
            if separateur || cle.eq_ignore_ascii_case("champ") || cle.is_empty() {
                continue;
            }
            v.push(Champ {
                cle: sans_gras(cle),
                valeur,
            });
            continue;
        }
        if let Some(puce) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            if let Some((cle, valeur)) = champ_en_gras(puce) {
                v.push(Champ { cle, valeur });
                puce_ouverte = true;
                continue;
            }
        }
        if puce_ouverte && (l.starts_with("  ") || l.starts_with('\t')) && !t.is_empty() {
            if let Some(dernier) = v.last_mut() {
                if !dernier.valeur.is_empty() {
                    dernier.valeur.push('\n');
                }
                dernier.valeur.push_str(t);
            }
            continue;
        }
        if !t.is_empty() {
            puce_ouverte = false;
        }
    }
    v
}

/// `**Situation** : 38 ans…` → `("Situation", "38 ans…")`.
fn champ_en_gras(texte: &str) -> Option<(String, String)> {
    let t = texte.trim();
    let reste = t.strip_prefix("**")?;
    let fin = reste.find("**")?;
    let cle = reste[..fin].trim().trim_end_matches(':').trim().to_string();
    let apres = reste[fin + 2..].trim_start();
    let valeur = apres.strip_prefix(':')?.trim().to_string();
    if cle.is_empty() {
        return None;
    }
    Some((cle, valeur))
}

fn sans_gras(texte: &str) -> String {
    texte.trim().trim_matches('*').trim().to_string()
}

fn resume(corps: &str, champs: &[Champ]) -> String {
    for l in corps.lines() {
        if let Some((cle, valeur)) = champ_en_gras(l) {
            if cle.eq_ignore_ascii_case("en une phrase") {
                return valeur;
            }
        }
    }
    if let Some(c) = champs.iter().find(|c| c.cle.eq_ignore_ascii_case("en une phrase")) {
        return c.valeur.clone();
    }
    // Première phrase de prose : ni tableau, ni puce, ni citation, ni titre.
    for paragraphe in corps.split("\n\n") {
        let p = paragraphe.trim();
        if p.is_empty() || p.starts_with(['|', '-', '*', '>', '#']) {
            continue;
        }
        let p = p.replace('\n', " ");
        return premiere_phrase(&p);
    }
    String::new()
}

fn premiere_phrase(p: &str) -> String {
    match p.find(". ") {
        Some(i) => p[..=i].trim().to_string(),
        None => p.trim().to_string(),
    }
}

/// Les citations en bloc `>` — une par paragraphe de citation.
fn citations(corps: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut courante = String::new();
    for l in corps.lines() {
        let t = l.trim();
        if let Some(c) = t.strip_prefix('>') {
            let c = c.trim();
            if c.is_empty() {
                if !courante.is_empty() {
                    v.push(std::mem::take(&mut courante));
                }
            } else {
                if !courante.is_empty() {
                    courante.push(' ');
                }
                courante.push_str(c);
            }
        } else if !courante.is_empty() {
            v.push(std::mem::take(&mut courante));
        }
    }
    if !courante.is_empty() {
        v.push(courante);
    }
    v
}

fn joindre(lignes: &[&str]) -> String {
    lignes.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le plan SIGA : fiches `####` rangées sous des groupes `###`, preuve dans
    /// le titre, champs en puces, « En une phrase ».
    const SIGA: &str = "---\ntitre: test\n---\n# Personas — les éleveurs\n\nVersion 4.\n\n## 1. Règle de construction\n\nLe terrain, pas un produit.\n\n## 4. Les fiches\n\nChaque fiche suit le même plan.\n\n### Élevage familial et pastoral\n\n#### P1 — Awa, l'éleveuse de volailles du village · preuve A\n\n**En une phrase** : ses poules sont sa caisse.\n\n- **Situation** : 38 ans, village.\n- **Douleurs** :\n  - pertes massives ;\n  - vaccins rares.\n- **Citations** : illustrative.\n\n#### P2 — Salif, l'agro-éleveur · preuve B\n\n**En une phrase** : il engraisse des béliers.\n\n### Autour de l'éleveur\n\n#### P16 — M. Sawadogo, le chargé de crédit agricole · preuve C\n\n**En une phrase** : il prête.\n\n## 6. Biais restants\n\nAucun biais caché.\n";

    /// Le plan TMS : fiches `###` directement sous une section `##`, champs en
    /// tableau, note entre parenthèses, citations en bloc.
    const TMS: &str = "# Le TMS doit tracer l'argent\n\nIntro.\n\n## Un marché pyramidal\n\n### Propriétaires\n\nTexte.\n\n## Sept personas\n\n### P1 — Boukary, propriétaire-chauffeur de deux camions\n\n| Champ | Contenu |\n|---|---|\n| Identité | 45 à 55 ans. |\n| Objectifs | Faire tourner ses camions. |\n\nSa douleur principale est l'argent qu'il ne voit pas. Un responsable le dit.\n\n> « Citation réelle » — Jacques\n>\n> « Citation illustrative »\n\n### P2 — Mme Kaboré, directrice d'un groupe (citernes, vrac)

Texte.

### P6 — Adama, chef de parc (persona à faible base de preuves)\n\nTexte.\n\n### P7 — Le client chargeur : acheteur logistique, SONABHY, ONG\n\nTexte.\n\n## Conclusion\n\nFin.\n";

    #[test]
    fn le_plan_siga_donne_trois_fiches_rangees_par_groupe() {
        let r = analyser(SIGA);
        assert_eq!(r.titre, "Personas — les éleveurs");
        assert_eq!(r.chapo, "Version 4.");
        let codes: Vec<&str> = r.fiches.iter().map(|f| f.code.as_str()).collect();
        assert_eq!(codes, ["P1", "P2", "P16"]);

        let awa = &r.fiches[0];
        assert_eq!(awa.nom, "Awa");
        assert_eq!(awa.role, "l'éleveuse de volailles du village");
        assert_eq!(awa.preuve.as_deref(), Some("A"));
        assert_eq!(awa.groupe.as_deref(), Some("Élevage familial et pastoral"));
        assert_eq!(awa.resume, "ses poules sont sa caisse.");
        let douleurs = awa.champs.iter().find(|c| c.cle == "Douleurs").unwrap();
        assert_eq!(douleurs.valeur, "- pertes massives ;\n- vaccins rares.");

        assert_eq!(r.fiches[2].groupe.as_deref(), Some("Autour de l'éleveur"));
        assert_eq!(r.fiches[2].preuve.as_deref(), Some("C"));
    }

    #[test]
    fn les_sections_sans_fiche_sont_le_contexte_du_rapport() {
        let r = analyser(SIGA);
        let titres: Vec<&str> = r.sections.iter().map(|s| s.titre.as_str()).collect();
        assert_eq!(titres, ["1. Règle de construction", "6. Biais restants"]);
    }

    #[test]
    fn le_plan_tms_lit_le_tableau_la_note_et_les_citations() {
        let r = analyser(TMS);
        let codes: Vec<&str> = r.fiches.iter().map(|f| f.code.as_str()).collect();
        assert_eq!(codes, ["P1", "P2", "P6", "P7"]);

        let boukary = &r.fiches[0];
        assert_eq!(boukary.groupe, None, "une section ## n'est pas un groupe");
        assert_eq!(boukary.preuve, None, "aucune preuve n'est inventée");
        assert_eq!(boukary.champs.len(), 2);
        assert_eq!(boukary.champs[1].cle, "Objectifs");
        assert_eq!(boukary.resume, "Sa douleur principale est l'argent qu'il ne voit pas.");
        assert_eq!(boukary.citations.len(), 2);

        assert_eq!(r.fiches[1].role, "directrice d'un groupe (citernes, vrac)");
        assert_eq!(r.fiches[1].note, None, "une précision n'est pas un avertissement");
        assert_eq!(r.fiches[2].nom, "Adama");
        assert_eq!(r.fiches[2].note.as_deref(), Some("persona à faible base de preuves"));
        assert_eq!(r.fiches[3].nom, "Le client chargeur");
        assert_eq!(r.fiches[3].role, "acheteur logistique, SONABHY, ONG");

        let titres: Vec<&str> = r.sections.iter().map(|s| s.titre.as_str()).collect();
        assert_eq!(titres, ["Un marché pyramidal", "Conclusion"]);
    }

    #[test]
    fn un_titre_qui_ressemble_a_un_code_n_est_pas_une_fiche() {
        assert!(titre_de_fiche("Priorités du projet").is_none());
        assert!(titre_de_fiche("P — rien").is_none());
        assert!(titre_de_fiche("P3 sans tiret").is_none());
        assert_eq!(titre_de_fiche("P12: Adama").map(|(c, _)| c), Some("P12".into()));
    }

    #[test]
    fn un_titre_dans_un_bloc_de_code_est_ignore() {
        let r = analyser("# T\n\n```\n### P1 — Faux, dans le code\n```\n");
        assert!(r.fiches.is_empty());
    }

    #[test]
    fn le_nom_de_fichier_annonce_le_rapport() {
        assert!(est_rapport_personas("Personas transport routier Afrique Ouest.md"));
        assert!(est_rapport_personas("personas-siga.md"));
        assert!(!est_rapport_personas("personas-siga.txt"));
        assert!(!est_rapport_personas("audit.md"));
    }
}
