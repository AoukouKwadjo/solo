//! La **grammaire** du contrat de connaissance (cf.
//! .claude/design/knowledge-syntax.md) et la **persistance** des éléments :
//! front-matter + blocs `:::` → un arbre de blocs → `element_connaissance`.
//! Déterministe, sans IA.
//!
//! ## Ce que ce module ne fait plus (`archi-id-decouplage-chemin`)
//!
//! Il ne sait pas d'où vient ce qu'il ingère. La dérivation du type et de la
//! clé depuis un chemin de fichier était une **règle du modèle** ; elle est
//! devenue un simple adaptateur d'entrée, dans `adaptateur_fichier`. Ici, un
//! élément est un type, une clé facultative, une valeur et une provenance —
//! rien qui suppose un système de fichiers.
//!
//! Conséquence voulue : `Path` n'apparaît nulle part dans ce fichier, et le
//! test de session S7 le vérifie.
//!
//! ## Ce qu'il ne fait plus non plus (`archi-adaptateur-contrat`)
//!
//! Il ne fait plus **entrer** : la porte est unique et vit dans `entree`. Ce
//! module tient la grammaire (`:::` + props YAML), la persistance élémentaire
//! (`upsert_*`, appelée par la porte) et la résolution des relations. Un bloc
//! parsé sait devenir un [`Entrant`] — c'est tout ce qui relie la grammaire au
//! contrat.

use serde::Deserialize;
use serde_json::Value;

use crate::db::Db;
use crate::error::AppResult;
use crate::projects::model::ElementConnaissance;
use crate::provenance::Provenance;

use super::entree::{admettre, Entrant, Lot};

/// Métadonnées de tête de fichier → une `ingestion`.
#[derive(Debug, Default, Deserialize, PartialEq)]
pub struct FrontMatter {
    pub projet: Option<String>,
    pub session: Option<String>,
    pub source: Option<String>,
    pub version: Option<u32>,
}

/// Un bloc parsé = un futur `element_connaissance`.
#[derive(Debug, PartialEq)]
pub struct BlocParse {
    pub type_code: String,
    /// `cle` = `props.code` (sert à la dédup).
    pub cle: Option<String>,
    pub props: Value,
    pub corps: String,
    pub enfants: Vec<BlocParse>,
}

// La grammaire est du **calcul pur** : elle reste compilée de l'autre côté de la
// frontière (`archi-coeur-portable`). Mais sans `systeme-natif`, plus aucun
// adaptateur ne lit de markdown — donc plus personne ne l'appelle. Ce n'est pas
// du code mort, c'est du code sans source ce jour-là.
#[cfg_attr(not(feature = "systeme-natif"), allow(dead_code))]
impl BlocParse {
    /// Charge utile stockée dans `element_connaissance.valeur`.
    pub fn valeur_json(&self) -> Value {
        serde_json::json!({ "props": self.props, "corps": self.corps })
    }

    /// Un bloc de la grammaire vu comme un entrant du contrat commun.
    ///
    /// C'est le seul pont entre la syntaxe `:::` et la porte d'entrée : la
    /// grammaire sait se présenter, elle n'en sait pas plus. Une source qui
    /// n'écrit pas de markdown construit ses entrants directement.
    pub fn en_entrant(&self) -> Entrant {
        Entrant::nouveau(self.type_code.clone(), self.valeur_json())
            .avec_cle(self.cle.clone())
            .avec_enfants(self.enfants.iter().map(BlocParse::en_entrant).collect())
    }
}

#[derive(Debug, PartialEq)]
pub struct FichierParse {
    pub front: FrontMatter,
    pub blocs: Vec<BlocParse>,
}

fn est_fermeture(l: &str) -> bool {
    l.trim() == ":::"
}

/// Renvoie le type si la ligne ouvre un bloc (`::: <type>`).
fn est_ouverture(l: &str) -> Option<String> {
    let reste = l.trim_start().strip_prefix(":::")?.trim();
    if !reste.is_empty()
        && reste
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        Some(reste.to_string())
    } else {
        None
    }
}

pub(super) fn yaml_vers_json(yaml: &str) -> Value {
    if yaml.trim().is_empty() {
        return Value::Null;
    }
    serde_yaml::from_str::<Value>(yaml).unwrap_or(Value::Null)
}

pub(super) fn extraire_cle(props: &Value) -> Option<String> {
    props.get("code")?.as_str().map(str::to_string)
}

/// Parse un fichier `.solo/` : front-matter YAML → `props`, puis corps markdown/SVG
/// + blocs `:::` éventuels → `(corps, enfants)` (réutilise `parse_contenu`).
///
/// Pur : il lit une chaîne, pas un fichier. C'est ce qui permet de relire une
/// version passée depuis `ingestion.charge_brute` sans toucher au disque.
pub(super) fn parse_fichier_solo(contenu: &str) -> (Value, String, Vec<BlocParse>) {
    let lines: Vec<&str> = contenu.lines().collect();
    let mut i = 0;
    let props = if lines.first().map(|l| l.trim()) == Some("---") {
        i = 1;
        let mut yaml = String::new();
        while i < lines.len() && lines[i].trim() != "---" {
            yaml.push_str(lines[i]);
            yaml.push('\n');
            i += 1;
        }
        if i < lines.len() {
            i += 1; // consomme le `---` fermant
        }
        yaml_vers_json(&yaml)
    } else {
        Value::Null
    };
    // Après le front-matter, plus de props `---` en tête → parse_contenu renvoie Null.
    let (_p, corps, enfants) = parse_contenu(&lines, &mut i);
    (props, corps, enfants)
}

/// Parse le contenu d'un bloc (après sa ligne d'ouverture) jusqu'au `:::`
/// fermant : props YAML optionnelles, corps markdown, blocs imbriqués.
pub(super) fn parse_contenu(lines: &[&str], i: &mut usize) -> (Value, String, Vec<BlocParse>) {
    let mut props = Value::Null;
    if lines.get(*i).map(|l| l.trim()) == Some("---") {
        *i += 1;
        let mut yaml = String::new();
        while *i < lines.len() && lines[*i].trim() != "---" {
            yaml.push_str(lines[*i]);
            yaml.push('\n');
            *i += 1;
        }
        if *i < lines.len() {
            *i += 1; // consomme le `---` fermant
        }
        props = yaml_vers_json(&yaml);
    }

    let mut corps: Vec<&str> = Vec::new();
    let mut enfants: Vec<BlocParse> = Vec::new();
    while *i < lines.len() {
        let l = lines[*i];
        if est_fermeture(l) {
            break;
        }
        if let Some(t) = est_ouverture(l) {
            *i += 1;
            let (p, c, e) = parse_contenu(lines, i);
            if *i < lines.len() && est_fermeture(lines[*i]) {
                *i += 1; // consomme le `:::` de l'enfant
            }
            enfants.push(BlocParse {
                type_code: t,
                cle: extraire_cle(&p),
                props: p,
                corps: c,
                enfants: e,
            });
        } else {
            corps.push(l);
            *i += 1;
        }
    }
    (props, corps.join("\n").trim().to_string(), enfants)
}

/// Parse le niveau racine : blocs + texte libre regroupé en blocs `narratif`.
/// Conservé pour les tests de grammaire et la future génération round-trip
/// (knowledge-syntax §8) ; l'entrée « fichier » passe par `adaptateur_fichier`.
#[allow(dead_code)]
fn parse_racine(lines: &[&str], i: &mut usize) -> Vec<BlocParse> {
    let mut blocs = Vec::new();
    let mut narratif: Vec<&str> = Vec::new();

    let vider = |narratif: &mut Vec<&str>, blocs: &mut Vec<BlocParse>| {
        let texte = narratif.join("\n");
        narratif.clear();
        if !texte.trim().is_empty() {
            blocs.push(BlocParse {
                type_code: "narratif".to_string(),
                cle: None,
                props: Value::Null,
                corps: texte.trim().to_string(),
                enfants: Vec::new(),
            });
        }
    };

    while *i < lines.len() {
        let l = lines[*i];
        if let Some(t) = est_ouverture(l) {
            vider(&mut narratif, &mut blocs);
            *i += 1;
            let (p, c, e) = parse_contenu(lines, i);
            if *i < lines.len() && est_fermeture(lines[*i]) {
                *i += 1;
            }
            blocs.push(BlocParse {
                type_code: t,
                cle: extraire_cle(&p),
                props: p,
                corps: c,
                enfants: e,
            });
        } else if est_fermeture(l) {
            *i += 1; // `:::` orphelin au niveau racine : ignoré
        } else {
            narratif.push(l);
            *i += 1;
        }
    }
    vider(&mut narratif, &mut blocs);
    blocs
}

/// Parse un fichier au format blocs complet (front-matter typé + blocs racine).
/// Conservé pour les tests de grammaire et la future génération round-trip ;
/// l'ingestion depuis un fichier vit dans `adaptateur_fichier`.
#[allow(dead_code)]
pub fn parse_fichier(contenu: &str) -> FichierParse {
    let lines: Vec<&str> = contenu.lines().collect();
    let mut i = 0;

    let front = if lines.first().map(|l| l.trim()) == Some("---") {
        i = 1;
        let mut yaml = String::new();
        while i < lines.len() && lines[i].trim() != "---" {
            yaml.push_str(lines[i]);
            yaml.push('\n');
            i += 1;
        }
        if i < lines.len() {
            i += 1; // consomme le `---` fermant
        }
        serde_yaml::from_str::<FrontMatter>(&yaml).unwrap_or_default()
    } else {
        FrontMatter::default()
    };

    let blocs = parse_racine(&lines, &mut i);
    FichierParse { front, blocs }
}

// ── Ingestion en base ───────────────────────────────────────────────────────

/// Crée le type s'il n'existe pas (vocabulaire contrôlé extensible) et renvoie son id.
pub(super) async fn upsert_type(db: &Db, code: &str) -> AppResult<i64> {
    sqlx::query("INSERT OR IGNORE INTO type_connaissance (code, libelle) VALUES (?, ?)")
        .bind(code)
        .bind(code)
        .execute(db)
        .await?;
    let id: i64 = sqlx::query_scalar("SELECT id FROM type_connaissance WHERE code = ?")
        .bind(code)
        .fetch_one(db)
        .await?;
    Ok(id)
}

/// Ce qu'une écriture a fait — et surtout, **si** elle a fait quelque chose.
///
/// `change = false` veut dire : la ligne existait déjà, à l'identique, et rien
/// n'a été écrit. C'est ce qui rend l'ingestion incrémentale
/// (`archi-ingestion-incrementale`, S49) : sans ce booléen, ré-ingérer un projet
/// inchangé produirait autant d'écritures — et autant de réveils de
/// l'orchestrateur — que la première fois.
pub(super) struct Ecrit {
    pub id: i64,
    pub uid: String,
    pub change: bool,
}

/// Insère ou met à jour un élément. Dédup = (projet, type, cle) quand `cle` ≠ None,
/// et **(parent, type, place)** pour un enfant anonyme.
///
/// Appelée **uniquement** par la porte d'entrée (`entree::admettre`) : c'est là
/// que se décide ce qui entre, et l'attribution d'identité comme l'enregistrement
/// des désignations en dépendent.
///
/// ## Ne réécrit que ce qui a changé (S49)
///
/// Avant d'écrire, on compare. Une ligne identique n'est **pas** touchée : ni
/// `UPDATE`, ni `maj_le`, ni entrée de journal.
#[allow(clippy::too_many_arguments)]
pub(super) async fn upsert_element(
    db: &Db,
    projet_id: i64,
    ingestion_id: i64,
    parent_id: Option<i64>,
    type_id: i64,
    cle: Option<&str>,
    valeur: &str,
    ordre: i64,
    provenance: &Provenance,
) -> AppResult<Ecrit> {
    // Retrouver la ligne : par sa désignation si elle en a une, sinon par sa
    // **place** sous son parent. Avant S49, un enfant anonyme était détruit puis
    // recréé à chaque entrée — donc toujours « changé », et d'un `uid` neuf.
    let existant: Option<(i64, String)> = match (cle, parent_id) {
        (Some(cle), _) => {
            sqlx::query_as(
                "SELECT id, uid FROM element_connaissance \
                 WHERE projet_id = ? AND type_id = ? AND cle = ?",
            )
            .bind(projet_id)
            .bind(type_id)
            .bind(cle)
            .fetch_optional(db)
            .await?
        }
        (None, Some(parent)) => {
            sqlx::query_as(
                "SELECT id, uid FROM element_connaissance \
                 WHERE parent_id = ? AND type_id = ? AND ordre = ? AND cle IS NULL",
            )
            .bind(parent)
            .bind(type_id)
            .bind(ordre)
            .fetch_optional(db)
            .await?
        }
        (None, None) => None,
    };

    if let Some((id, uid)) = existant {
        // Ce qui est déjà là, tel quel.
        let actuel: (String, i64, String, Option<String>, Option<i64>) = sqlx::query_as(
            "SELECT valeur, ordre, source, repere_origine, parent_id \
             FROM element_connaissance WHERE id = ?",
        )
        .bind(id)
        .fetch_one(db)
        .await?;
        if actuel.0 == valeur
            && actuel.1 == ordre
            && actuel.2 == provenance.source
            && actuel.3.as_deref() == provenance.repere.as_deref()
            && actuel.4 == parent_id
        {
            // **Rien à faire.** Une entrée qui ne change rien n'écrit rien.
            if let Some(cle) = cle {
                let _ = crate::alias::enregistrer(db, projet_id, cle, &uid).await?;
            }
            return Ok(Ecrit {
                id,
                uid,
                change: false,
            });
        }
        {
            // Remplace la partie **anonyme** du sous-arbre : un enfant sans
            // désignation ne peut être retrouvé d'une entrée à l'autre, donc il
            // est réécrit ; sans cela, ré-ingérer accumulerait des doublons.
            //
            // Un enfant **désigné**, lui, survit et sera mis à jour en place par
            // la branche ci-dessus. Le supprimer lui aurait fait perdre son
            // `uid` à chaque ré-ingestion — et emporté ses relations au passage
            // (CASCADE). La garantie de `archi-id-interne` ne tenait donc que
            // pour les racines ; c'est le spécimen composite (S14) qui l'a
            // montré, parce qu'il est le premier dont les enfants portent à la
            // fois une désignation et des liens.
            // Le surplus d'enfants anonymes est retiré par la porte, seule à
            // savoir combien l'entrée en apporte (`retirer_enfants_en_trop`).
            // Les autres sont retrouvés par leur place et mis à jour **en
            // place** — c'est ce qui remplace le « détruire et recréer ».
            // La provenance suit, l'identité non. Un élément qui revient par un
            // autre canal reste le même élément (`uid` intact) mais vient
            // désormais d'ailleurs — c'est toute la différence entre une
            // identité et un attribut ordinaire. `cree_le` n'est pas touché :
            // c'est la date de **première** entrée.
            sqlx::query(
                "UPDATE element_connaissance SET ingestion_id = ?, parent_id = ?, valeur = ?, \
                 ordre = ?, source = ?, repere_origine = ?, \
                 maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
                 WHERE id = ?",
            )
            .bind(ingestion_id)
            .bind(parent_id)
            .bind(valeur)
            .bind(ordre)
            .bind(&provenance.source)
            .bind(provenance.repere.as_deref())
            .bind(id)
            .execute(db)
            .await?;
            // La désignation repointe vers le même élément : c'est l'identité qui
            // est stable, pas le chemin par lequel on la nomme.
            //
            // Le verdict est déjà consigné par `alias` en cas de conflit :
            // l'élément entre, seule sa désignation ne lui est pas attribuée.
            if let Some(cle) = cle {
                let _ = crate::alias::enregistrer(db, projet_id, cle, &uid).await?;
            }
            return Ok(Ecrit {
                id,
                uid,
                change: true,
            });
        }
    }
    // L'identité est attribuée ICI, au moment où l'élément entre — et nulle part
    // ailleurs. Une ré-ingestion passe par la branche `UPDATE` ci-dessus, qui ne
    // touche pas à `uid` (cf. `archi-id-interne`).
    let uid = crate::identite::nouvel_uid();
    let res = sqlx::query(
        "INSERT INTO element_connaissance \
         (projet_id, ingestion_id, type_id, parent_id, cle, valeur, ordre, uid, \
          source, repere_origine) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(projet_id)
    .bind(ingestion_id)
    .bind(type_id)
    .bind(parent_id)
    .bind(cle)
    .bind(valeur)
    .bind(ordre)
    .bind(&uid)
    .bind(&provenance.source)
    .bind(provenance.repere.as_deref())
    .execute(db)
    .await?;
    let id = res.last_insert_rowid();
    if let Some(cle) = cle {
        // Un seul endroit connu où une désignation lisible devient une identité
        // (`archi-id-alias`) — et c'est ici, à l'entrée.
        let _ = crate::alias::enregistrer(db, projet_id, cle, &uid).await?;
    }
    Ok(Ecrit {
        id,
        uid,
        change: true,
    })
}

/// Retire les enfants anonymes **en trop** sous un parent : ceux dont la place
/// dépasse ce que l'entrée apporte.
///
/// Remplace le « détruire tous les enfants anonymes puis les recréer » d'avant
/// S49, qui leur faisait perdre leur `uid` à chaque ré-ingestion et rendait
/// toute entrée « changeante » même quand rien n'avait bougé.
pub(super) async fn retirer_enfants_en_trop(
    db: &Db,
    parent_id: i64,
    combien_restent: i64,
) -> AppResult<u64> {
    let res = sqlx::query(
        "DELETE FROM element_connaissance \
         WHERE parent_id = ? AND cle IS NULL AND ordre >= ?",
    )
    .bind(parent_id)
    .bind(combien_restent)
    .execute(db)
    .await?;
    Ok(res.rows_affected())
}

/// Fait entrer **un** élément sans passer par un fichier.
///
/// C'est la preuve que la béquille du chemin est retirée (`archi-id-provenance`) :
/// une saisie, une ligne de tableur ou une entrée faite dans un navigateur n'ont
/// ni fichier ni emplacement, et doivent pouvoir entrer sans exception. Le type
/// et la clé sont fournis par l'appelant au lieu d'être déduits d'un chemin.
///
/// Depuis `archi-adaptateur-contrat`, ce n'est plus qu'un lot d'un seul entrant
/// passé par la porte commune — le cas le plus simple du contrat, pas un chemin
/// d'exception.
///
/// Renvoie l'`id` de l'élément créé ou mis à jour.
pub async fn ingerer_element(
    db: &Db,
    projet_id: i64,
    type_code: &str,
    cle: Option<&str>,
    valeur: &Value,
    provenance: &Provenance,
) -> AppResult<i64> {
    let lot = Lot::nouveau(provenance.clone(), "json")
        .avec_charge(valeur.to_string())
        .avec_elements(vec![
            Entrant::nouveau(type_code, valeur.clone()).avec_cle(cle.map(str::to_string))
        ]);
    let admission = admettre(db, projet_id, &lot).await?;
    admission
        .racines
        .first()
        .copied()
        .ok_or_else(|| anyhow::anyhow!("l'élément n'est pas entré").into())
}

/// Liste les éléments de connaissance d'un projet (avec le code de type), à plat,
/// triés par `ordre` ; l'UI reconstruit l'arbre via `parent_id`.
pub async fn lister_connaissance(
    db: &Db,
    projet_id: i64,
) -> AppResult<Vec<ElementConnaissance>> {
    let elems = sqlx::query_as::<_, ElementConnaissance>(
        // `cree_le` est exposé sous le nom `entre_le` : c'est bien la date
        // d'entrée, et une ré-ingestion (UPDATE) ne la touche pas.
        "SELECT e.id, e.uid, e.parent_id, t.code AS type_code, e.cle, e.valeur, e.ordre, \
                e.source, e.repere_origine, e.cree_le AS entre_le \
         FROM element_connaissance e JOIN type_connaissance t ON t.id = e.type_id \
         WHERE e.projet_id = ? ORDER BY e.ordre",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(elems)
}

/// Résout les relations transverses écrites par Claude en blocs `relations`
/// (`liens: [{de, type, vers}]`, où `de`/`vers` sont des `cle` d'éléments) vers
/// des lignes `element_relation` (`source_id`/`cible_id`). À lancer après
/// l'ingestion, une fois tous les éléments (donc toutes les `cle`) en base.
///
/// Solo ne déduit aucune relation : il transporte celles que Claude a décidées.
/// Un lien dont `de` ou `vers` ne correspond à aucune `cle` connue est ignoré
/// (l'exploration peut être partielle). Idempotent : `INSERT OR IGNORE` sur la
/// contrainte `UNIQUE(source_id, cible_id, type)`.
pub async fn resoudre_relations(db: &Db, projet_id: i64) -> AppResult<u32> {
    // La correspondance « code lisible → identité » ne se refait plus ici : elle
    // est tenue à l'entrée, en un seul endroit connu (`archi-id-alias`).
    let par_code = crate::alias::table(db, projet_id).await?;
    // `element_relation` référence encore des `id` : on traduit l'identité en
    // clé primaire au dernier moment. La table d'alias, elle, reste portable.
    let uid_vers_id: std::collections::HashMap<String, i64> =
        sqlx::query_as::<_, (String, i64)>(
            "SELECT uid, id FROM element_connaissance WHERE projet_id = ?",
        )
        .bind(projet_id)
        .fetch_all(db)
        .await?
        .into_iter()
        .collect();

    // Blocs `relations` ingérés : leur `valeur` JSON porte `props.liens`.
    let blocs: Vec<String> = sqlx::query_scalar(
        "SELECT e.valeur FROM element_connaissance e \
         JOIN type_connaissance t ON t.id = e.type_id \
         WHERE e.projet_id = ? AND t.code = 'relations'",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;

    // Vocabulaire tenu par le contrat d'entrée : la porte crée les mêmes
    // relations pour les liens qu'une entrée apporte (`archi-entree-composite`),
    // et deux listes divergentes finiraient par accepter ici ce qu'elle refuse.
    const TYPES: &[&str] = super::entree::TYPES_RELATION;

    // On repart d'une ardoise propre pour ces deux genres : un lien corrigé doit
    // faire disparaître son anomalie, sinon la liste devient un bruit qu'on
    // cesse de lire — et le bénéfice de la tâche avec.
    crate::anomalie::purger(db, projet_id, crate::anomalie::CODE_ORPHELIN).await?;
    crate::anomalie::purger(db, projet_id, crate::anomalie::TYPE_RELATION_INCONNU).await?;

    let mut n = 0;
    for valeur in &blocs {
        let v: Value = serde_json::from_str(valeur).unwrap_or(Value::Null);
        let liens = match v.get("props").and_then(|p| p.get("liens")).and_then(|l| l.as_array()) {
            Some(l) => l,
            None => continue,
        };
        for lien in liens {
            let de = lien.get("de").and_then(|x| x.as_str());
            let vers = lien.get("vers").and_then(|x| x.as_str());
            let type_rel = lien.get("type").and_then(|x| x.as_str());
            let (Some(de), Some(vers), Some(type_rel)) = (de, vers, type_rel) else {
                continue;
            };
            if !TYPES.contains(&type_rel) {
                // Pas de relation inventée — mais plus de disparition muette.
                crate::anomalie::signaler(
                    db,
                    projet_id,
                    crate::anomalie::TYPE_RELATION_INCONNU,
                    type_rel,
                    &format!(
                        "le lien « {de} → {vers} » déclare un type « {type_rel} » inconnu ;                          les types acceptés sont {}. Le lien n'a pas été créé.",
                        TYPES.join(", ")
                    ),
                )
                .await?;
                continue;
            }
            // Un code que le projet ne connaît pas : le lien n'entre pas, et on
            // dit lequel et pourquoi (`archi-id-validation`).
            for (role, code) in [("de", de), ("vers", vers)] {
                if !par_code.contains_key(code) {
                    crate::anomalie::signaler(
                        db,
                        projet_id,
                        crate::anomalie::CODE_ORPHELIN,
                        code,
                        &format!(
                            "le lien « {de} → {vers} » désigne en « {role} » un code « {code} »                              qu'aucun élément du projet ne porte. Le lien n'a pas été créé."
                        ),
                    )
                    .await?;
                }
            }
            let (Some(source_uid), Some(cible_uid)) = (par_code.get(de), par_code.get(vers))
            else {
                continue;
            };
            let (Some(&source_id), Some(&cible_id)) =
                (uid_vers_id.get(source_uid), uid_vers_id.get(cible_uid))
            else {
                continue;
            };
            let res = sqlx::query(
                "INSERT OR IGNORE INTO element_relation (source_id, cible_id, type) \
                 VALUES (?, ?, ?)",
            )
            .bind(source_id)
            .bind(cible_id)
            .bind(type_rel)
            .execute(db)
            .await?;
            n += res.rows_affected() as u32;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COMPTEUR: AtomicU64 = AtomicU64::new(0);

    async fn pool_test() -> Db {
        let _ = COMPTEUR.fetch_add(1, Ordering::Relaxed);
        db::connect_test().await
    }

    async fn creer_projet_test(pool: &Db) -> i64 {
        let res = sqlx::query(
            "INSERT INTO projet (nom, chemin, source_detection, uid) \
             VALUES ('p', '/tmp/p', 'manuel', ?)",
        )
        .bind(crate::identite::nouvel_uid())
        .execute(pool)
        .await
        .unwrap();
        res.last_insert_rowid()
    }

    /// Ce que fait un adaptateur : parser, puis présenter un lot à la porte.
    /// Aucun test de ce module n'écrit en base autrement.
    async fn admettre_markdown(pool: &Db, pid: i64, src: &str) {
        let fichier = parse_fichier(src);
        let lot = Lot::nouveau(Provenance::fichier("test.md"), "markdown")
            .avec_charge(src)
            .avec_elements(fichier.blocs.iter().map(BlocParse::en_entrant).collect());
        admettre(pool, pid, &lot).await.unwrap();
    }

    const EXEMPLE: &str = r#"---
projet: laravel-shop
session: 2026-06-22T18-00_42
source: claude
version: 1
---

::: titre
État du projet
:::

::: carte-stat
---
valeur: 12
label: Tâches ouvertes
couleur: emerald
---
:::

::: lancement
---
commandes:
  - code: vscode
    cmd: "code ."
    auto: true
    ordre: 1
---
:::

::: analyse
Projet **Laravel 11** monorepo.
:::
"#;

    #[test]
    fn parse_l_exemple() {
        let f = parse_fichier(EXEMPLE);

        assert_eq!(f.front.projet.as_deref(), Some("laravel-shop"));
        assert_eq!(f.front.source.as_deref(), Some("claude"));
        assert_eq!(f.blocs.len(), 4);

        // titre (corps)
        assert_eq!(f.blocs[0].type_code, "titre");
        assert_eq!(f.blocs[0].corps, "État du projet");

        // carte-stat (props)
        assert_eq!(f.blocs[1].type_code, "carte-stat");
        assert_eq!(f.blocs[1].props["valeur"], 12);
        assert_eq!(f.blocs[1].corps, "");

        // lancement (liste de commandes)
        assert_eq!(f.blocs[2].type_code, "lancement");
        let cmds = f.blocs[2].props["commandes"].as_array().unwrap();
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0]["code"], "vscode");
        assert_eq!(cmds[0]["auto"], true);

        // analyse (markdown)
        assert_eq!(f.blocs[3].type_code, "analyse");
        assert!(f.blocs[3].corps.contains("Laravel 11"));
    }

    #[test]
    fn imbrication_et_cle() {
        let src = r#"::: section
---
code: parent-1
---
::: note
---
code: enfant-1
---
texte
:::
:::
"#;
        let f = parse_fichier(src);
        assert_eq!(f.blocs.len(), 1);
        assert_eq!(f.blocs[0].cle.as_deref(), Some("parent-1"));
        assert_eq!(f.blocs[0].enfants.len(), 1);
        assert_eq!(f.blocs[0].enfants[0].cle.as_deref(), Some("enfant-1"));
        assert_eq!(f.blocs[0].enfants[0].corps, "texte");
    }

    #[tokio::test]
    async fn ingestion_cree_elements_et_types() {
        let pool = pool_test().await;
        let pid = creer_projet_test(&pool).await;

        admettre_markdown(&pool, pid, EXEMPLE).await;

        let n: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM element_connaissance WHERE projet_id = ?")
                .bind(pid)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(n, 4); // titre, carte-stat, lancement, analyse

        let nt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM type_connaissance")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(nt >= 4);

        pool.close().await;
    }

    #[tokio::test]
    async fn ingestion_dedup_par_cle() {
        let pool = pool_test().await;
        let pid = creer_projet_test(&pool).await;

        let v1 = "::: note\n---\ncode: x\n---\nv1\n:::\n";
        let v2 = "::: note\n---\ncode: x\n---\nv2\n:::\n";
        admettre_markdown(&pool, pid, v1).await;
        admettre_markdown(&pool, pid, v2).await;

        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM element_connaissance WHERE projet_id = ? AND cle = 'x'",
        )
        .bind(pid)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(n, 1); // dédup : un seul élément

        let valeur: String = sqlx::query_scalar(
            "SELECT valeur FROM element_connaissance WHERE projet_id = ? AND cle = 'x'",
        )
        .bind(pid)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(valeur.contains("v2")); // mis à jour

        pool.close().await;
    }

    #[tokio::test]
    async fn resoudre_relations_relie_par_cle() {
        let pool = pool_test().await;
        let pid = creer_projet_test(&pool).await;

        // Deux actions (cle) + un bloc `relations` qui les relie par leurs codes.
        let src = r#"::: niveau
---
code: cache-redis
---
Installer Redis
:::

::: niveau
---
code: install-docker
---
Installer Docker
:::

::: relations
---
liens:
  - de: cache-redis
    type: depend_de
    vers: install-docker
  - de: cache-redis
    type: depend_de
    vers: cle-inexistante
---
:::
"#;
        admettre_markdown(&pool, pid, src).await;

        let n = resoudre_relations(&pool, pid).await.unwrap();
        assert_eq!(n, 1); // 1 lien résolu ; celui vers `cle-inexistante` ignoré

        let (source_cle, cible_cle): (String, String) = sqlx::query_as(
            "SELECT s.cle, c.cle FROM element_relation r \
             JOIN element_connaissance s ON s.id = r.source_id \
             JOIN element_connaissance c ON c.id = r.cible_id \
             WHERE r.type = 'depend_de'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(source_cle, "cache-redis");
        assert_eq!(cible_cle, "install-docker");

        // Idempotent : re-résoudre ne crée pas de doublon.
        let n2 = resoudre_relations(&pool, pid).await.unwrap();
        assert_eq!(n2, 0);
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM element_relation")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(total, 1);

        pool.close().await;
    }
}
