//! **Adaptateur d'entrée « tableur »** — tâche d'idéation `archi-source-tableur`,
//! deuxième des trois spécimens du Socle.
//!
//! « Importer une feuille de calcul ou un formulaire en ligne, avec un mapping
//! déclaré de chaque colonne. Casse l'hypothèse « une entrée produit un élément
//! racine » — celle que la saisie directe partage encore avec le fichier, et qui
//! est écrite noir sur blanc dans le contrat de connaissance. »
//!
//! ## L'hypothèse que ce spécimen casse
//!
//! Un fichier `.solo/` donne **une** racine. Une saisie aussi. Une feuille de
//! calcul en donne autant qu'elle a de lignes — et pourtant elle ne compte que
//! pour **une entrée** : une ingestion, une charge brute, une provenance.
//!
//! Le contrat de S11 l'avait prévu (`Lot.elements` est un vecteur). Ce spécimen
//! est ce qui transforme cette prévoyance en fait vérifié.
//!
//! ## Le mapping est déclaré, jamais deviné
//!
//! Rien ici ne devine qu'une colonne « Titre » alimente un titre. Le mapping dit
//! quelle colonne va vers quel concept, et **une colonne non déclarée ne rentre
//! pas** — mais elle laisse une trace (`archi-id-validation`), parce qu'une
//! colonne oubliée dans un import de 300 lignes, c'est 300 informations perdues
//! sans que rien ne le signale.
//!
//! Le mapping *gagnerait* à viser un vocabulaire contrôlé ; il n'en dépend pas.
//! En faire un prérequis ferait dépendre le Socle du thème Décision, ce qui
//! contredirait son statut de préalable strict.

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::db::Db;
use crate::error::AppResult;
use crate::provenance::Provenance;

use super::entree::{admettre, Entrant, Lot};

/// Genre d'anomalie propre à cette source : une colonne présente dans la feuille
/// qu'aucune règle du mapping ne réclame.
pub const COLONNE_NON_DECLAREE: &str = "colonne-non-declaree";

/// Ce qu'une colonne alimente. `vers` est le nom de la propriété produite — un
/// concept, à terme contrôlé.
#[derive(Debug, Clone, Deserialize)]
pub struct Colonne {
    pub colonne: String,
    pub vers: String,
}

/// La déclaration d'import, fournie par l'appelant. Sans elle, rien n'entre :
/// c'est le contraire d'une détection automatique.
#[derive(Debug, Clone, Deserialize)]
pub struct Mapping {
    /// Type des éléments produits — un par ligne.
    pub type_code: String,
    /// Séparateur de colonnes. `,` par défaut ; les tableurs francophones
    /// exportent en `;`, et le deviner serait déjà deviner quelque chose.
    #[serde(default)]
    pub separateur: Option<String>,
    /// Colonne dont la valeur sert de **désignation** lisible. Facultative :
    /// une feuille peut n'avoir aucune colonne d'identifiant.
    #[serde(default)]
    pub colonne_cle: Option<String>,
    /// Colonne dont la valeur devient le corps de l'élément (le texte long).
    #[serde(default)]
    pub colonne_corps: Option<String>,
    /// Exiger que chaque `vers` désigne un **concept déclaré**
    /// (`archi-concept-vocabulaire`). Faux par défaut : le Socle ne dépend pas
    /// du Catalogue, l'import marche sans — au prix de synonymes à rapprocher
    /// plus tard, ce que l'idéation assume explicitement.
    #[serde(default)]
    pub concepts_requis: bool,
    /// Les colonnes déclarées. Celles qui manquent laissent une trace.
    pub colonnes: Vec<Colonne>,
}

impl Mapping {
    fn separateur(&self) -> char {
        self.separateur
            .as_deref()
            .and_then(|s| s.chars().next())
            .unwrap_or(',')
    }
}

/// Un constat fait pendant la lecture, à consigner **avant** d'entrer.
///
/// L'adaptateur reste une fonction pure : il ne signale rien lui-même, il dit ce
/// qu'il a vu. C'est l'import qui persiste — la séparation vaut d'être tenue,
/// c'est elle qui rend la lecture testable sans base.
#[derive(Debug, Clone, PartialEq)]
pub struct Ecart {
    pub genre: String,
    pub sujet: String,
    pub detail: String,
}

/// Ce qu'une lecture produit : un lot prêt à entrer, et ce qu'elle a constaté.
#[derive(Debug, Clone)]
pub struct Rapport {
    pub lot: Lot,
    pub ecarts: Vec<Ecart>,
    /// Lignes de données retenues (l'en-tête et les lignes vides ne comptent pas).
    pub lignes: usize,
}

/// Ce qu'un import a produit.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Import {
    /// Éléments entrés — une ligne, un élément.
    pub elements: u32,
    /// Constats consignés dans `anomalie`.
    pub ecarts: u32,
}

// ── Lecture d'un tableur délimité ───────────────────────────────────────────

/// Découpe un texte délimité en lignes de champs.
///
/// Guillemets doubles gérés (avec `""` pour un guillemet littéral), y compris
/// autour d'un séparateur ou d'un retour à la ligne — sans quoi une seule
/// cellule contenant une virgule décalerait toute la feuille en silence.
fn decouper(texte: &str, separateur: char) -> Vec<Vec<String>> {
    let mut lignes = Vec::new();
    let mut ligne: Vec<String> = Vec::new();
    let mut champ = String::new();
    let mut entre_guillemets = false;
    let mut chars = texte.chars().peekable();

    while let Some(c) = chars.next() {
        if entre_guillemets {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    champ.push('"');
                } else {
                    entre_guillemets = false;
                }
            } else {
                champ.push(c);
            }
            continue;
        }
        match c {
            '"' if champ.is_empty() => entre_guillemets = true,
            c if c == separateur => ligne.push(std::mem::take(&mut champ)),
            '\r' => {} // CRLF : le \n qui suit termine la ligne
            '\n' => {
                ligne.push(std::mem::take(&mut champ));
                lignes.push(std::mem::take(&mut ligne));
            }
            _ => champ.push(c),
        }
    }
    if !champ.is_empty() || !ligne.is_empty() {
        ligne.push(champ);
        lignes.push(ligne);
    }
    lignes
}

/// Lit une feuille délimitée selon un mapping déclaré. Fonction **pure** : ni
/// base, ni disque — un texte et une déclaration entrent, un rapport sort.
pub fn lire(contenu: &str, mapping: &Mapping) -> AppResult<Rapport> {
    let lignes = decouper(contenu, mapping.separateur());
    let entete = lignes
        .first()
        .ok_or_else(|| anyhow::anyhow!("feuille vide : pas même une ligne d'en-tête"))?;
    let entete: Vec<String> = entete.iter().map(|c| c.trim().to_string()).collect();

    let position = |nom: &str| entete.iter().position(|c| c == nom);
    let mut ecarts = Vec::new();

    // Une colonne déclarée mais absente de la feuille : l'import continue (les
    // autres colonnes sont bonnes), mais on dit laquelle manque.
    for c in &mapping.colonnes {
        if position(&c.colonne).is_none() {
            ecarts.push(Ecart {
                genre: COLONNE_NON_DECLAREE.into(),
                sujet: c.colonne.clone(),
                detail: format!(
                    "le mapping déclare la colonne « {} » ; la feuille ne la contient pas. \
                     Les autres colonnes sont entrées. Corrige le mapping ou l'export.",
                    c.colonne
                ),
            });
        }
    }
    // L'inverse, et c'est le cas coûteux : une colonne pleine de données qu'aucune
    // règle ne réclame. Elle n'entre pas — mais plus en silence.
    let declarees: Vec<&str> = mapping
        .colonnes
        .iter()
        .map(|c| c.colonne.as_str())
        .chain(mapping.colonne_cle.as_deref())
        .chain(mapping.colonne_corps.as_deref())
        .collect();
    for col in &entete {
        if col.is_empty() || declarees.contains(&col.as_str()) {
            continue;
        }
        ecarts.push(Ecart {
            genre: COLONNE_NON_DECLAREE.into(),
            sujet: col.clone(),
            detail: format!(
                "la colonne « {col} » est présente dans la feuille mais aucune règle du \
                 mapping ne la réclame : son contenu n'est pas entré. Ajoute-la au mapping \
                 si elle compte."
            ),
        });
    }

    let mut elements = Vec::new();
    for ligne in lignes.iter().skip(1) {
        // Une ligne vide au bout d'un export n'est pas une donnée.
        if ligne.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let champ = |nom: &str| -> Option<&str> {
            position(nom)
                .and_then(|i| ligne.get(i))
                .map(|v| v.trim())
                .filter(|v| !v.is_empty())
        };

        let mut props = Map::new();
        for c in &mapping.colonnes {
            if let Some(valeur) = champ(&c.colonne) {
                props.insert(c.vers.clone(), Value::String(valeur.to_string()));
            }
        }
        let corps = mapping
            .colonne_corps
            .as_deref()
            .and_then(champ)
            .unwrap_or("")
            .to_string();
        let cle = mapping
            .colonne_cle
            .as_deref()
            .and_then(champ)
            .map(str::to_string);

        // Même forme que tout le reste : `{ props, corps }`. Une source qui
        // produirait sa propre forme ferait gagner un cas à chaque consommateur.
        elements.push(
            Entrant::nouveau(
                mapping.type_code.clone(),
                serde_json::json!({ "props": Value::Object(props), "corps": corps }),
            )
            .avec_cle(cle),
        );
    }

    let lignes_retenues = elements.len();
    Ok(Rapport {
        // Une feuille = **une** entrée, quel que soit le nombre de lignes.
        lot: Lot::nouveau(Provenance::depuis("tableur", None), "csv")
            .avec_charge(contenu)
            .avec_elements(elements),
        ecarts,
        lignes: lignes_retenues,
    })
}

/// Importe une feuille : consigne les écarts, puis fait entrer le lot.
///
/// L'ordre compte. Si l'entrée échoue, les écarts constatés restent visibles —
/// c'est justement quand un import se passe mal qu'on a besoin de savoir ce que
/// la lecture avait vu.
pub async fn importer(
    db: &Db,
    projet_id: i64,
    contenu: &str,
    mapping: &Mapping,
) -> AppResult<Import> {
    let rapport = lire(contenu, mapping)?;

    // Refus **à l'écriture**, avant que rien n'entre : un vocabulaire inconnu
    // découvert après coup ne se corrige plus qu'à la main, ligne par ligne.
    if mapping.concepts_requis {
        let vises: Vec<&str> = mapping.colonnes.iter().map(|c| c.vers.as_str()).collect();
        crate::concept::exiger(db, &vises).await?;
    }

    // Ardoise propre : une colonne ajoutée au mapping doit faire disparaître son
    // écart, sinon la liste devient un bruit de fond qu'on cesse de lire.
    crate::anomalie::purger(db, projet_id, COLONNE_NON_DECLAREE).await?;
    for e in &rapport.ecarts {
        crate::anomalie::signaler(db, projet_id, &e.genre, &e.sujet, &e.detail).await?;
    }

    let admission = admettre(db, projet_id, &rapport.lot).await?;
    Ok(Import {
        elements: admission.elements,
        ecarts: rapport.ecarts.len() as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapping() -> Mapping {
        Mapping {
            type_code: "tache".into(),
            separateur: Some(";".into()),
            colonne_cle: Some("id".into()),
            colonne_corps: Some("description".into()),
            concepts_requis: false,
            colonnes: vec![
                Colonne {
                    colonne: "titre".into(),
                    vers: "titre".into(),
                },
                Colonne {
                    colonne: "etat".into(),
                    vers: "statut".into(),
                },
            ],
        }
    }

    #[test]
    fn une_feuille_donne_une_ligne_par_element() {
        let csv = "id;titre;etat;description\n\
                   t1;Premier;ouvert;à faire\n\
                   t2;Second;clos;fait\n";
        let r = lire(csv, &mapping()).unwrap();
        assert_eq!(r.lignes, 2);
        assert_eq!(r.lot.elements.len(), 2);
        assert_eq!(r.lot.elements[0].cle.as_deref(), Some("t1"));
        assert_eq!(r.lot.elements[0].valeur["props"]["statut"], "ouvert");
        assert_eq!(r.lot.elements[1].valeur["corps"], "fait");
        assert!(r.ecarts.is_empty());
    }

    #[test]
    fn les_guillemets_protegent_separateur_et_retour_ligne() {
        let csv = "id;titre;etat;description\n\
                   t1;\"Premier; puis second\";ouvert;\"deux\nlignes\"\n";
        let r = lire(csv, &mapping()).unwrap();
        assert_eq!(r.lot.elements.len(), 1);
        assert_eq!(
            r.lot.elements[0].valeur["props"]["titre"],
            "Premier; puis second"
        );
        assert_eq!(r.lot.elements[0].valeur["corps"], "deux\nlignes");
    }

    #[test]
    fn une_colonne_non_reclamee_laisse_une_trace() {
        let csv = "id;titre;etat;description;budget\nt1;A;ouvert;x;4200\n";
        let r = lire(csv, &mapping()).unwrap();
        assert_eq!(r.ecarts.len(), 1);
        assert_eq!(r.ecarts[0].sujet, "budget");
        // …et son contenu n'est pas entré subrepticement.
        assert!(r.lot.elements[0].valeur["props"].get("budget").is_none());
    }

    #[test]
    fn une_colonne_declaree_absente_laisse_une_trace_sans_bloquer() {
        let csv = "id;titre;description\nt1;A;x\n";
        let r = lire(csv, &mapping()).unwrap();
        assert_eq!(r.lignes, 1);
        assert_eq!(r.ecarts.len(), 1);
        assert_eq!(r.ecarts[0].sujet, "etat");
        assert_eq!(r.lot.elements[0].valeur["props"]["titre"], "A");
    }

    #[test]
    fn une_feuille_sans_colonne_de_cle_entre_quand_meme() {
        let mut m = mapping();
        m.colonne_cle = None;
        let csv = "titre;etat;description\nA;ouvert;x\nB;clos;y\n";
        let r = lire(csv, &m).unwrap();
        assert_eq!(r.lot.elements.len(), 2);
        assert!(r.lot.elements.iter().all(|e| e.cle.is_none()));
    }

    #[test]
    fn les_lignes_vides_ne_sont_pas_des_donnees() {
        let csv = "id;titre;etat;description\nt1;A;ouvert;x\n\n;;;\n";
        assert_eq!(lire(csv, &mapping()).unwrap().lignes, 1);
    }

    #[test]
    fn une_feuille_vide_est_une_erreur_lisible() {
        let e = lire("", &mapping()).unwrap_err().to_string();
        assert!(e.contains("feuille vide"), "message obscur : {e}");
    }
}
