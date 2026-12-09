//! Les **notes** d'un projet — Documents › Notes.
//!
//! ## Deux exemplaires, une règle
//!
//! Une note s'écrit dans Solo (au bureau **ou au téléphone** : l'écrire ne
//! demande ni disque ni runner), et vit aussi dans le projet, en
//! `.solo/notes/<code>.md` — là où l'IA du projet la lit et peut y répondre,
//! même quand Solo n'est pas ouvert. Il y a donc deux exemplaires, et aucun ne
//! doit écraser l'autre en silence.
//!
//! La synchronisation est **à trois voies** ([`etat`]) : le texte de Solo (`D`),
//! le fichier (`F`), et le dernier texte que les deux ont partagé (`S`). Celui
//! qui n'a pas bougé depuis `S` cède ; si les deux ont bougé, c'est un
//! **conflit**, et c'est la personne qui tranche. Rien n'est fusionné
//! automatiquement — la même règle que la synchronisation entre magasins (S44).
//!
//! ## Où vivent les trois textes
//!
//! Nulle part de neuf : dans `ingestion.charge_brute`, repérée par
//! `notes/<code>.md` (migration 0049) — la trace que chaque entrée laisse déjà
//! (décision n° 11). `D` est la dernière entrée, quelle qu'en soit la source ;
//! `S`, la dernière venue du **fichier** (lu sur le disque, ou écrit dessus par
//! Solo, qui le consigne alors comme tel). Le disque, lui, n'est lu que par
//! l'agent : ce module ne touche à aucun fichier (`archi-coeur-portable`).
//!
//! ## Pourquoi la synchronisation générique ignore `.solo/notes/`
//!
//! `ingerer_projet` relit tous les fichiers sans comparer : il ferait de `F` le
//! texte courant, et une note modifiée dans Solo mais pas encore envoyée serait
//! remplacée par l'ancienne version du fichier. Les notes n'entrent donc que par
//! ici.

use serde::Serialize;
use serde_json::json;
use sqlx::Row;

use crate::db::Db;
use crate::error::AppResult;
use crate::provenance::{Provenance, SAISIE};

use super::connaissance::parse_fichier_solo;
use super::entree::{admettre, Entrant, Lot};

/// Le type des notes : celui que la collection `notes` donne à
/// `.solo/notes/<code>.md` (migration 0052).
pub const TYPE_NOTE: &str = "notes";
/// Le dossier, sous `.solo/`.
pub const DOSSIER_NOTES: &str = "notes";

/// La colonne d'audit `ingestion.source` traduit `fichier` par `claude_mcp`
/// (`entree::canal_audit`, dette documentée là-bas) : c'est elle qui distingue
/// ici ce qui vient du disque de ce qui a été saisi.
const SOURCE_AUDIT_FICHIER: &str = "claude_mcp";

/// Le repère d'une note : son chemin relatif à `.solo/`.
pub fn repere(code: &str) -> String {
    format!("{DOSSIER_NOTES}/{code}.md")
}

/// Un code de note devient un nom de fichier : on n'accepte que ce qui ne peut
/// ni remonter d'un dossier, ni changer de sens d'un système à l'autre.
pub fn code_valide(code: &str) -> bool {
    let premier_ok = code.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    premier_ok
        && code.len() <= 64
        && code.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Un code lisible tiré du titre, unique parmi `existants`.
pub fn code_depuis_titre(titre: &str, existants: &[String]) -> String {
    let mut base = String::new();
    for c in titre.to_lowercase().chars() {
        let c = match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ÿ' => 'y',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            base.push(c);
        } else if !base.ends_with('-') && !base.is_empty() {
            base.push('-');
        }
    }
    let mut base: String = base.trim_end_matches('-').chars().take(48).collect();
    base = base.trim_end_matches('-').to_string();
    if base.is_empty() {
        base = "note".into();
    }
    if !existants.iter().any(|e| e == &base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|c| !existants.iter().any(|e| e == c))
        .unwrap_or(base)
}

/// Le fichier d'une note : son titre en front-matter, puis le corps tel
/// qu'écrit — blocs `:::` et mentions `[[code]]` compris.
pub fn composer(titre: &str, corps: &str) -> String {
    // Le titre passe par JSON : une chaîne JSON est une chaîne YAML valide, et
    // un « : » ou un « # » dans un titre ne casse plus le front-matter.
    let titre = serde_json::to_string(titre.trim()).unwrap_or_else(|_| "\"\"".into());
    format!("---\ntitre: {titre}\n---\n\n{}\n", corps.trim_end())
}

/// L'inverse de [`composer`] : `(titre, corps)`. Un fichier écrit à la main
/// sans front-matter est un corps sans titre.
pub fn decomposer(texte: &str) -> (String, String) {
    let texte = texte.replace("\r\n", "\n");
    let (props, _, _) = parse_fichier_solo(&texte);
    let titre = props
        .get("titre")
        .or_else(|| props.get("title"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let corps = match texte.strip_prefix("---\n") {
        Some(reste) => match reste.find("\n---") {
            Some(fin) => reste[fin + 4..].trim_start_matches(['\n', '\r']).to_string(),
            None => texte.clone(),
        },
        None => texte.clone(),
    };
    (titre, corps.trim_end().to_string())
}

/// Un bloc analysé, prêt à rendre : la même forme qu'un élément lu en base
/// (`NoeudConnaissance` côté interface), sans identité.
#[derive(Debug, Clone, Serialize)]
pub struct NoeudApercu {
    pub type_code: String,
    pub cle: Option<String>,
    pub props: serde_json::Value,
    pub corps: String,
    pub enfants: Vec<NoeudApercu>,
}

fn vers_apercu(b: &super::connaissance::BlocParse) -> NoeudApercu {
    NoeudApercu {
        type_code: b.type_code.clone(),
        cle: b.cle.clone(),
        props: b.props.clone(),
        corps: b.corps.clone(),
        enfants: b.enfants.iter().map(vers_apercu).collect(),
    }
}

/// Analyse un texte de connaissance **avec le parseur de l'ingestion** : ce que
/// l'éditeur montre est exactement ce que Solo comprendra. Fonction pure.
pub fn apercu(texte: &str) -> Vec<NoeudApercu> {
    let (_, _, enfants) = parse_fichier_solo(&texte.replace("\r\n", "\n"));
    enfants.iter().map(vers_apercu).collect()
}

/// Deux textes égaux au sens d'une note : fins de ligne et espaces de fin
/// ignorés — un éditeur qui ajoute une ligne vide n'a rien changé.
fn egaux(a: &str, b: &str) -> bool {
    let n = |s: &str| s.replace("\r\n", "\n").trim_end().to_string();
    n(a) == n(b)
}

/// Où en est une note entre Solo et le projet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EtatNote {
    /// Les deux exemplaires sont identiques.
    AJour,
    /// Solo a changé (ou le fichier n'existe pas) : l'envoyer au projet.
    AEnvoyer,
    /// Le fichier a changé (l'IA du projet y a écrit) : le relire.
    ARecevoir,
    /// Les deux ont changé depuis le dernier échange : la personne tranche.
    Conflit,
    /// Le disque n'a pas été lu (un appareil n'en a pas) : Solo ne sait que ce
    /// qu'il a envoyé.
    Envoyee,
}

/// La règle à trois voies. `d` : Solo, `s` : le dernier texte partagé, `f` : le
/// fichier — `None` quand il n'existe pas. Fonction pure, et seul endroit où
/// cette règle existe.
pub fn etat(d: Option<&str>, s: Option<&str>, f: Option<&str>) -> EtatNote {
    match (d, f) {
        (None, Some(_)) => EtatNote::ARecevoir,
        (Some(_), None) | (None, None) => EtatNote::AEnvoyer,
        (Some(d), Some(f)) if egaux(d, f) => EtatNote::AJour,
        (Some(d), Some(f)) => match s {
            Some(s) if egaux(s, f) => EtatNote::AEnvoyer,
            Some(s) if egaux(s, d) => EtatNote::ARecevoir,
            _ => EtatNote::Conflit,
        },
    }
}

/// Ce que Solo sait sans lire le disque.
pub fn etat_sans_disque(d: Option<&str>, s: Option<&str>) -> EtatNote {
    match (d, s) {
        (Some(d), Some(s)) if egaux(d, s) => EtatNote::Envoyee,
        _ => EtatNote::AEnvoyer,
    }
}

/// Une note, telle que Solo la connaît.
#[derive(Debug, Clone, Serialize)]
pub struct Note {
    pub code: String,
    pub titre: String,
    /// Le corps markdown, tel qu'écrit.
    pub corps: String,
    /// Le fichier entier (front-matter compris) : ce que Solo écrirait.
    pub texte: String,
    pub maj_le: String,
    /// Le dernier texte partagé avec le fichier, s'il y en a eu un.
    #[serde(skip)]
    pub synchronise: Option<String>,
}

async fn derniere_charge(db: &Db, projet_id: i64, repere: &str, source: Option<&str>) -> AppResult<Option<String>> {
    let mut sql = String::from(
        "SELECT charge_brute FROM ingestion WHERE projet_id = ? AND repere = ? AND charge_brute IS NOT NULL",
    );
    if source.is_some() {
        sql.push_str(" AND source = ?");
    }
    sql.push_str(" ORDER BY id DESC LIMIT 1");
    let mut q = sqlx::query_scalar::<_, String>(&sql).bind(projet_id).bind(repere);
    if let Some(s) = source {
        q = q.bind(s);
    }
    Ok(q.fetch_optional(db).await?)
}

/// Les notes du projet, la plus récemment modifiée en tête.
pub async fn lister(db: &Db, projet_id: i64) -> AppResult<Vec<Note>> {
    let lignes = sqlx::query(
        "SELECT e.cle, e.maj_le FROM element_connaissance e \
         JOIN type_connaissance t ON t.id = e.type_id \
         WHERE e.projet_id = ? AND t.code = ? AND e.parent_id IS NULL AND e.cle IS NOT NULL \
         ORDER BY e.maj_le DESC, e.id DESC",
    )
    .bind(projet_id)
    .bind(TYPE_NOTE)
    .fetch_all(db)
    .await?;
    let mut notes = Vec::with_capacity(lignes.len());
    for l in lignes {
        let code: String = l.try_get("cle")?;
        let maj_le: String = l.try_get("maj_le")?;
        if let Some(n) = charger(db, projet_id, &code, maj_le).await? {
            notes.push(n);
        }
    }
    Ok(notes)
}

async fn charger(db: &Db, projet_id: i64, code: &str, maj_le: String) -> AppResult<Option<Note>> {
    let r = repere(code);
    let Some(texte) = derniere_charge(db, projet_id, &r, None).await? else {
        return Ok(None);
    };
    let synchronise = derniere_charge(db, projet_id, &r, Some(SOURCE_AUDIT_FICHIER)).await?;
    let (titre, corps) = decomposer(&texte);
    Ok(Some(Note {
        code: code.to_string(),
        titre: if titre.is_empty() { code.to_string() } else { titre },
        corps,
        texte,
        maj_le,
        synchronise,
    }))
}

/// Une note par son code.
pub async fn obtenir(db: &Db, projet_id: i64, code: &str) -> AppResult<Option<Note>> {
    let maj: Option<String> = sqlx::query_scalar(
        "SELECT e.maj_le FROM element_connaissance e JOIN type_connaissance t ON t.id = e.type_id \
         WHERE e.projet_id = ? AND t.code = ? AND e.parent_id IS NULL AND e.cle = ?",
    )
    .bind(projet_id)
    .bind(TYPE_NOTE)
    .bind(code)
    .fetch_optional(db)
    .await?;
    match maj {
        Some(m) => charger(db, projet_id, code, m).await,
        None => Ok(None),
    }
}

/// Fait entrer un texte de note par la porte commune. `depuis_fichier` dit si
/// ce texte est celui du disque (lu, ou écrit par Solo) : c'est ce qui en fait
/// le dernier texte partagé.
async fn admettre_texte(db: &Db, projet_id: i64, code: &str, texte: &str, depuis_fichier: bool) -> AppResult<()> {
    let (props, corps, enfants) = parse_fichier_solo(&texte.replace("\r\n", "\n"));
    let entrant = Entrant::nouveau(TYPE_NOTE, json!({ "props": props, "corps": corps }))
        .avec_cle(Some(code.to_string()))
        .avec_enfants(enfants.iter().map(|b| b.en_entrant()).collect());
    let provenance = if depuis_fichier {
        Provenance::fichier(repere(code))
    } else {
        Provenance::depuis(SAISIE, Some(repere(code)))
    };
    let lot = Lot::nouveau(provenance, "markdown")
        .avec_charge(texte)
        .avec_elements(vec![entrant]);
    admettre(db, projet_id, &lot).await?;
    Ok(())
}

/// Enregistre une note écrite dans Solo. Sans `code`, c'en est une nouvelle :
/// son code naît de son titre.
pub async fn enregistrer(db: &Db, projet_id: i64, code: Option<&str>, titre: &str, corps: &str) -> AppResult<Note> {
    let titre = titre.trim();
    if titre.is_empty() && corps.trim().is_empty() {
        return Err(anyhow::anyhow!("une note vide n'a rien à enregistrer").into());
    }
    let code = match code.map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => {
            if !code_valide(c) {
                return Err(anyhow::anyhow!("code de note invalide : « {c} » (minuscules, chiffres et tirets)").into());
            }
            c.to_string()
        }
        None => {
            let existants: Vec<String> = lister(db, projet_id).await?.into_iter().map(|n| n.code).collect();
            let depart = if titre.is_empty() { "note" } else { titre };
            code_depuis_titre(depart, &existants)
        }
    };
    let titre = if titre.is_empty() { code.as_str() } else { titre };
    admettre_texte(db, projet_id, &code, &composer(titre, corps), false).await?;
    obtenir(db, projet_id, &code)
        .await?
        .ok_or_else(|| anyhow::anyhow!("note introuvable après enregistrement").into())
}

/// Le fichier a été lu (ou vient d'être écrit par Solo) : son texte devient
/// celui de Solo **et** le dernier texte partagé.
pub async fn recevoir(db: &Db, projet_id: i64, code: &str, texte: &str) -> AppResult<()> {
    if !code_valide(code) {
        return Err(anyhow::anyhow!("nom de fichier de note invalide : « {code} »").into());
    }
    admettre_texte(db, projet_id, code, texte, true).await
}

/// Retire une note de Solo. Le fichier, s'il existe, est l'affaire de l'agent.
pub async fn supprimer(db: &Db, projet_id: i64, code: &str) -> AppResult<bool> {
    let n = sqlx::query(
        "DELETE FROM element_connaissance WHERE projet_id = ? AND parent_id IS NULL AND cle = ? \
         AND type_id = (SELECT id FROM type_connaissance WHERE code = ?)",
    )
    .bind(projet_id)
    .bind(code)
    .bind(TYPE_NOTE)
    .execute(db)
    .await?
    .rows_affected();
    Ok(n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::model::NouveauProjet;

    #[test]
    fn la_regle_a_trois_voies() {
        use EtatNote::*;
        assert_eq!(etat(Some("a"), Some("a"), Some("a")), AJour);
        assert_eq!(etat(Some("b"), Some("a"), Some("a")), AEnvoyer, "Solo seul a changé");
        assert_eq!(etat(Some("a"), Some("a"), Some("b")), ARecevoir, "le fichier seul a changé");
        assert_eq!(etat(Some("b"), Some("a"), Some("c")), Conflit, "les deux ont changé");
        assert_eq!(etat(Some("b"), None, Some("c")), Conflit, "jamais partagés, et différents");
        assert_eq!(etat(Some("a"), None, None), AEnvoyer, "pas encore de fichier");
        assert_eq!(etat(None, None, Some("a")), ARecevoir, "écrite par l'IA du projet");
        assert_eq!(etat(Some("a\r\n"), Some("x"), Some("a\n\n")), AJour, "fins de ligne ignorées");
        assert_eq!(etat_sans_disque(Some("a"), Some("a")), Envoyee);
        assert_eq!(etat_sans_disque(Some("b"), Some("a")), AEnvoyer);
    }

    #[test]
    fn codes_et_fichier() {
        assert_eq!(code_depuis_titre("Réunion client : lundi", &[]), "reunion-client-lundi");
        assert_eq!(code_depuis_titre("Idée", &["idee".into()]), "idee-2");
        assert_eq!(code_depuis_titre("???", &[]), "note");
        assert!(code_valide("reunion-2"));
        for mauvais in ["", "../x", "A", "a/b", "-a", "a b"] {
            assert!(!code_valide(mauvais), "{mauvais}");
        }
        let texte = composer("Titre : avec deux-points", "Corps\n\n::: decision\n---\ntitre: X\n---\n:::");
        let (t, c) = decomposer(&texte);
        assert_eq!(t, "Titre : avec deux-points");
        assert!(c.starts_with("Corps") && c.ends_with(":::"), "{c}");
        let a = apercu(&c);
        assert!(a.iter().any(|n| n.type_code == "decision" && n.props["titre"] == "X"), "{a:?}");
    }

    #[tokio::test]
    async fn ecrire_envoyer_recevoir() {
        let db = crate::db::connect_test().await;
        let p = crate::projects::service::creer_projet(
            &db,
            &NouveauProjet { nom: "N".into(), chemin: "C:/n".into(), type_projet: None, description: None },
        )
        .await
        .unwrap()
        .id;

        let n = enregistrer(&db, p, None, "Réunion", "Premier jet").await.unwrap();
        assert_eq!(n.code, "reunion");
        assert!(n.synchronise.is_none(), "rien n'a encore été partagé");
        assert_eq!(etat(Some(&n.texte), n.synchronise.as_deref(), None), EtatNote::AEnvoyer);

        // Solo écrit le fichier, puis le consigne comme partagé.
        recevoir(&db, p, &n.code, &n.texte).await.unwrap();
        let n = obtenir(&db, p, "reunion").await.unwrap().unwrap();
        assert_eq!(etat(Some(&n.texte), n.synchronise.as_deref(), Some(&n.texte)), EtatNote::AJour);

        // L'IA du projet répond dans le fichier.
        let f = composer("Réunion", "Premier jet\n\nRéponse de l'IA");
        assert_eq!(etat(Some(&n.texte), n.synchronise.as_deref(), Some(&f)), EtatNote::ARecevoir);
        recevoir(&db, p, "reunion", &f).await.unwrap();
        let n = obtenir(&db, p, "reunion").await.unwrap().unwrap();
        assert!(n.corps.ends_with("Réponse de l'IA"));

        // Une seconde note du même titre ne prend pas le même code.
        assert_eq!(enregistrer(&db, p, None, "Réunion", "x").await.unwrap().code, "reunion-2");
        assert_eq!(lister(&db, p).await.unwrap().len(), 2);
        assert!(supprimer(&db, p, "reunion-2").await.unwrap());
        assert_eq!(lister(&db, p).await.unwrap().len(), 1);
        assert!(enregistrer(&db, p, Some("../x"), "T", "c").await.is_err());
    }
}
