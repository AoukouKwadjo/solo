//! **Le contrat d'entrée** — tâche d'idéation `archi-adaptateur-contrat`.
//!
//! « Définir ce que toute source doit fournir pour entrer — une désignation, un
//! contenu, une provenance — et écrire un adaptateur par source. Ajouter la
//! dictée, un tableur ou une interface externe ne touche alors à aucune autre
//! source. »
//!
//! ## Une porte, des adaptateurs
//!
//! Le contrat tient en deux formes et une fonction :
//!
//! - [`Entrant`] — ce qu'il faut pour qu'**un** élément entre : un type, une
//!   désignation facultative, une valeur, et ses enfants ;
//! - [`Lot`] — ce qu'une source fournit **en une entrée** : une provenance, une
//!   charge brute pour l'audit, et **N** entrants. Jamais « une entrée = un
//!   élément » : cette hypothèse-là est celle du fichier, pas celle du modèle ;
//! - [`admettre`] — la seule porte. C'est le seul endroit du cœur qui écrit dans
//!   `ingestion` et `element_connaissance`.
//!
//! Un adaptateur est alors **une fonction qui produit un `Lot`**, et rien de
//! plus : il n'a ni base, ni identité, ni désignation à attribuer. C'est ce qui
//! rend l'ajout d'une source inoffensif pour les autres — il n'y a rien à
//! partager entre elles.
//!
//! ## Deux amendements, deux spécimens
//!
//! Le contrat a été écrit avant les sources qui l'éprouvent ; les deux derniers
//! spécimens l'ont corrigé, chacun sur un point que rien n'annonçait :
//!
//! | Spécimen | Ce qu'il a révélé |
//! |---|---|
//! | tableur (S13) | deux désignations identiques dans **une même entrée** se fusionnaient en silence |
//! | composite (S14) | une entrée peut connaître des **liens** entre ce qu'elle apporte, et n'a pas à attendre une passe ultérieure |
//!
//! ## Une règle du contrat, révélée par un spécimen
//!
//! Dans **une même entrée**, une désignation ne peut désigner qu'un élément. Le
//! deuxième spécimen (S13) a montré que sans cette règle, deux lignes portant le
//! même identifiant se dédupliquaient l'une l'autre : la seconde écrasait la
//! première, en silence, dans le seul cas où l'intention de fusion est exclue.
//! Entre deux entrées, la fusion reste voulue — c'est elle qui fait qu'un
//! fichier ré-ingéré reste le même élément.
//!
//! ## Ce que ce module ne sait pas
//!
//! Ni chemin, ni fichier, ni encodage, ni feuille de calcul. Si un jour un `Path`
//! apparaît ici, la béquille retirée par `archi-id-decouplage-chemin` est
//! revenue par la fenêtre — un test de session le vérifie.

use serde_json::Value;

use crate::db::Db;
use crate::error::AppResult;
use crate::provenance::Provenance;

use super::connaissance::{upsert_element, upsert_type};

/// Ce qu'une source doit fournir pour qu'**un** élément entre.
///
/// La `cle` est facultative : une saisie ou une ligne de tableur n'a pas
/// forcément de désignation, et lui en inventer une serait fabriquer une
/// identité — précisément ce que `archi-id-interne` a retiré au chemin.
#[derive(Debug, Clone, PartialEq)]
pub struct Entrant {
    pub type_code: String,
    pub cle: Option<String>,
    pub valeur: Value,
    pub enfants: Vec<Entrant>,
}

impl Entrant {
    /// Un élément sans désignation ni enfant — le cas le plus pauvre, et un cas
    /// parfaitement valide.
    pub fn nouveau(type_code: impl Into<String>, valeur: Value) -> Self {
        Self {
            type_code: type_code.into(),
            cle: None,
            valeur,
            enfants: Vec::new(),
        }
    }

    /// Attache une désignation lisible (le `code` des fichiers écrits à la main).
    pub fn avec_cle(mut self, cle: Option<String>) -> Self {
        self.cle = cle;
        self
    }

    /// Attache des enfants — l'imbrication est du ressort de la source.
    pub fn avec_enfants(mut self, enfants: Vec<Entrant>) -> Self {
        self.enfants = enfants;
        self
    }

    /// Nombre d'éléments que cet entrant fera entrer, lui compris.
    fn compte(&self) -> u32 {
        1 + self.enfants.iter().map(Entrant::compte).sum::<u32>()
    }
}

/// Les types de relation que le magasin accepte (`element_relation.type` porte
/// le même `CHECK`). Vocabulaire fermé, volontairement : Solo **transporte** des
/// liens décidés ailleurs, il n'en invente pas.
pub const TYPES_RELATION: &[&str] = &["resout", "regroupe", "depend_de"];

/// Un lien entre deux désignations, apporté **par l'entrée elle-même**.
///
/// Révélé par le troisième spécimen (`archi-entree-composite`) : un lot dont les
/// membres se référencent connaît ses liens au moment où il entre, et n'a aucune
/// raison d'attendre une passe de résolution ultérieure. Les désignations sont
/// résolues après que tous les éléments du lot sont posés.
#[derive(Debug, Clone, PartialEq)]
pub struct Lien {
    pub de: String,
    pub type_lien: String,
    pub vers: String,
}

/// Ce qu'une source fournit **en une entrée**.
///
/// `elements` est un vecteur, et ce n'est pas un détail : un tableur produit des
/// centaines d'éléments pour une seule entrée, un lot cohésif en produit
/// plusieurs qui se référencent. Le contrat le prévoit dès l'origine, sinon la
/// première source qui n'est pas un fichier demandera une exception.
#[derive(Debug, Clone, PartialEq)]
pub struct Lot {
    /// D'où ça vient. Portée telle quelle par chaque élément admis.
    pub provenance: Provenance,
    /// Le format brut annoncé par la source (`markdown`, `json`, `csv`…). Pure
    /// information d'audit : le cœur n'en déduit rien.
    pub format: String,
    /// La charge telle que la source l'a reçue, conservée comme trace.
    pub charge_brute: String,
    /// Les racines. Zéro est permis : une source peut n'avoir rien à dire.
    pub elements: Vec<Entrant>,
    /// Les liens que l'entrée apporte entre les désignations qu'elle connaît.
    pub liens: Vec<Lien>,
}

impl Lot {
    /// Un lot vide d'une provenance donnée — les entrants s'ajoutent ensuite.
    pub fn nouveau(provenance: Provenance, format: impl Into<String>) -> Self {
        Self {
            provenance,
            format: format.into(),
            charge_brute: String::new(),
            elements: Vec::new(),
            liens: Vec::new(),
        }
    }

    /// Remplace la trace d'audit conservée pour ce lot.
    pub fn avec_charge(mut self, charge_brute: impl Into<String>) -> Self {
        self.charge_brute = charge_brute.into();
        self
    }

    /// Remplace les racines du lot.
    pub fn avec_elements(mut self, elements: Vec<Entrant>) -> Self {
        self.elements = elements;
        self
    }

    /// Déclare les liens internes à l'entrée.
    pub fn avec_liens(mut self, liens: Vec<Lien>) -> Self {
        self.liens = liens;
        self
    }
}

/// Ce qu'une entrée a produit. Le compte est explicite parce qu'une source qui
/// croit faire entrer 300 lignes et en fait entrer 3 doit pouvoir s'en rendre
/// compte sans requête supplémentaire.
#[derive(Debug, Clone, PartialEq)]
pub struct Admission {
    pub ingestion_id: i64,
    /// Les `id` des racines, dans l'ordre du lot.
    pub racines: Vec<i64>,
    /// Éléments admis, enfants compris.
    pub elements: u32,
    /// Liens internes effectivement créés.
    pub liens: u32,
    /// Éléments **réellement écrits** — créés ou modifiés
    /// (`archi-ingestion-incrementale`, S49).
    pub changes: u32,
    /// Éléments retrouvés **identiques**, et donc pas réécrits. Sur une
    /// ré-ingestion sans modification, `inchanges == elements` et le journal ne
    /// bouge pas : personne n'est réveillé pour rien.
    pub inchanges: u32,
    /// Enfants anonymes retirés parce que l'entrée n'en apporte plus autant.
    pub retires: u32,
}

/// Traduit une provenance vers le vocabulaire fermé de `ingestion.source`.
///
// DETTE (héritée de `archi-id-provenance`) : cette colonne porte un `CHECK`
// fermé à trois valeurs, dont aucune ne nomme le canal « fichier ». D'où cette
// traduction, qui écrit sciemment une valeur fausse. La provenance **vraie** est
// sur l'élément depuis S6 ; cette colonne n'est plus qu'une trace d'audit. La
// corriger demande de reconstruire la table, ce que SQLite ne permet pas sans
// casser `element_connaissance.ingestion_id`.
fn canal_audit(source: &str) -> &'static str {
    match source {
        crate::provenance::SCAN => "scan",
        crate::provenance::FICHIER => "claude_mcp",
        _ => "manuel",
    }
}

/// **La porte.** Fait entrer un lot : une `ingestion` (la trace) puis ses
/// `element_connaissance` (parents avant enfants, dédup par désignation).
///
/// Tout ce qui entre dans Solo passe ici, quelle que soit la source. Un
/// adaptateur qui écrirait lui-même en base contournerait du même coup
/// l'attribution d'identité (`archi-id-interne`), l'enregistrement des
/// désignations (`archi-id-alias`) et le signalement des conflits
/// (`archi-id-validation`) — les trois acquis du thème Identité.
pub async fn admettre(db: &Db, projet_id: i64, lot: &Lot) -> AppResult<Admission> {
    let res = sqlx::query(
        "INSERT INTO ingestion (projet_id, source, format, charge_brute, statut, repere) \
         VALUES (?, ?, ?, ?, 'structure', ?)",
    )
    .bind(projet_id)
    .bind(canal_audit(&lot.provenance.source))
    .bind(&lot.format)
    .bind(&lot.charge_brute)
    // Ce qui rend l'historique d'un fichier retrouvable (migration 0049).
    .bind(&lot.provenance.repere)
    .execute(db)
    .await?;
    let ingestion_id = res.last_insert_rowid();

    let mut racines = Vec::with_capacity(lot.elements.len());
    // Ce qui a réellement changé (S49) : les `uid` écrits, et rien d'autre.
    let mut changes: Vec<String> = Vec::new();
    let mut inchanges: u32 = 0;
    let mut retires: u32 = 0;
    // Désignations déjà vues **dans cette entrée**. Révélé par le spécimen
    // tableur (S13) : deux lignes portant le même identifiant se dédupliquaient
    // l'une l'autre par (projet, type, cle), et la seconde écrasait la première
    // sans un mot. Entre deux entrées, cette fusion est voulue — c'est ce qui
    // fait qu'un fichier ré-ingéré reste le même élément. À l'intérieur d'une
    // seule entrée, c'est une erreur de la source, jamais une intention.
    let mut designations: std::collections::HashSet<(String, String)> =
        std::collections::HashSet::new();
    // Pile (entrant, parent, ordre) : un parent est inséré avant ses enfants,
    // sinon la clé étrangère `parent_id` n'aurait rien à viser.
    let mut pile: Vec<(&Entrant, Option<i64>, i64)> = lot
        .elements
        .iter()
        .enumerate()
        .rev()
        .map(|(i, e)| (e, None, i as i64))
        .collect();

    while let Some((entrant, parent_id, ordre)) = pile.pop() {
        let type_id = upsert_type(db, &entrant.type_code).await?;
        // Même arbitrage qu'ailleurs (`archi-id-validation`) : le premier arrivé
        // garde son nom, le second entre **quand même**, sans désignation.
        let mut cle = entrant.cle.as_deref();
        if let Some(c) = cle {
            if !designations.insert((entrant.type_code.clone(), c.to_string())) {
                crate::anomalie::signaler(
                    db,
                    projet_id,
                    crate::anomalie::CODE_DUPLIQUE,
                    c,
                    &format!(
                        "deux éléments d'une même entrée revendiquent le code « {c} » ; \
                         le premier le garde, le second est entré sans désignation. \
                         Sans ce garde-fou, le second écraserait le premier en silence."
                    ),
                )
                .await?;
                cle = None;
            }
        }
        let ecrit = upsert_element(
            db,
            projet_id,
            ingestion_id,
            parent_id,
            type_id,
            cle,
            &entrant.valeur.to_string(),
            ordre,
            &lot.provenance,
        )
        .await?;
        if ecrit.change {
            changes.push(ecrit.uid.clone());
        } else {
            inchanges += 1;
        }
        if parent_id.is_none() {
            racines.push(ecrit.id);
        }
        // Les enfants anonymes que l'entrée n'apporte plus disparaissent ; ceux
        // qu'elle apporte encore sont retrouvés à leur place et mis à jour sans
        // perdre leur identité (S14, préservé autrement depuis S49).
        retires += super::connaissance::retirer_enfants_en_trop(
            db,
            ecrit.id,
            entrant.enfants.len() as i64,
        )
        .await? as u32;
        for (i, enfant) in entrant.enfants.iter().enumerate().rev() {
            pile.push((enfant, Some(ecrit.id), i as i64));
        }
    }

    let liens = poser_liens(db, projet_id, &lot.liens).await?;

    // **Le quatrième usage du journal** (`archi-ingestion-incrementale`) : ce qui
    // est entré et a changé y laisse une trace, et rien d'autre. C'est ce qui
    // permet à l'orchestrateur (S46) de réagir à une ingestion — et de **ne pas**
    // réagir à une ré-ingestion identique.
    for uid in &changes {
        crate::journal::consigner(
            db,
            crate::journal::ELEMENT_PORTE,
            uid,
            &format!("entré par « {} »", lot.provenance.source),
        )
        .await?;
    }

    Ok(Admission {
        ingestion_id,
        racines,
        elements: lot.elements.iter().map(Entrant::compte).sum(),
        liens,
        changes: changes.len() as u32,
        inchanges,
        retires,
    })
}

/// Crée les liens qu'une entrée apporte, une fois tous ses éléments posés.
///
/// Les désignations sont résolues par la table d'alias — le seul endroit connu
/// où un code devient une identité (`archi-id-alias`). Une entrée qui veut
/// cloisonner ses membres le fait donc **en nommant** : c'est à l'adaptateur de
/// préfixer, pas à la porte d'inventer une notion de portée.
async fn poser_liens(db: &Db, projet_id: i64, liens: &[Lien]) -> AppResult<u32> {
    if liens.is_empty() {
        return Ok(0);
    }
    let par_code = crate::alias::table(db, projet_id).await?;
    let uid_vers_id: std::collections::HashMap<String, i64> = sqlx::query_as::<_, (String, i64)>(
        "SELECT uid, id FROM element_connaissance WHERE projet_id = ?",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();

    // L'entrée répond de ses propres constats, et d'eux seuls : un lien corrigé
    // efface son anomalie, ceux des autres entrées restent (cf. `purger_codes`).
    let sujets: Vec<String> = liens
        .iter()
        .flat_map(|l| [l.de.clone(), l.vers.clone()])
        .collect();
    crate::anomalie::purger_codes(db, projet_id, crate::anomalie::LIEN_ORPHELIN, &sujets).await?;

    let mut n = 0;
    for lien in liens {
        if !TYPES_RELATION.contains(&lien.type_lien.as_str()) {
            crate::anomalie::signaler(
                db,
                projet_id,
                crate::anomalie::TYPE_RELATION_INCONNU,
                &lien.type_lien,
                &format!(
                    "le lien « {} → {} » déclare un type « {} » inconnu ; les types acceptés \
                     sont {}. Le lien n'a pas été créé.",
                    lien.de,
                    lien.vers,
                    lien.type_lien,
                    TYPES_RELATION.join(", ")
                ),
            )
            .await?;
            continue;
        }
        for (role, code) in [("de", &lien.de), ("vers", &lien.vers)] {
            if !par_code.contains_key(code) {
                crate::anomalie::signaler(
                    db,
                    projet_id,
                    crate::anomalie::LIEN_ORPHELIN,
                    code,
                    &format!(
                        "l'entrée déclare le lien « {} → {} » ; son « {role} » désigne « {code} », \
                         qui n'est ni un membre de cette entrée ni un élément connu du projet. \
                         Le lien n'a pas été créé.",
                        lien.de, lien.vers
                    ),
                )
                .await?;
            }
        }
        let (Some(source_uid), Some(cible_uid)) = (par_code.get(&lien.de), par_code.get(&lien.vers))
        else {
            continue;
        };
        let (Some(&source_id), Some(&cible_id)) =
            (uid_vers_id.get(source_uid), uid_vers_id.get(cible_uid))
        else {
            continue;
        };
        let res = sqlx::query(
            "INSERT OR IGNORE INTO element_relation (source_id, cible_id, type) VALUES (?, ?, ?)",
        )
        .bind(source_id)
        .bind(cible_id)
        .bind(&lien.type_lien)
        .execute(db)
        .await?;
        n += res.rows_affected() as u32;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn un_lot_compte_ses_enfants() {
        let lot = Lot::nouveau(Provenance::saisie(), "json").avec_elements(vec![
            Entrant::nouveau("note", json!({}))
                .avec_enfants(vec![Entrant::nouveau("detail", json!({}))]),
            Entrant::nouveau("note", json!({})),
        ]);
        assert_eq!(lot.elements.iter().map(Entrant::compte).sum::<u32>(), 3);
    }

    #[test]
    fn le_canal_d_audit_ne_ment_que_sur_le_fichier() {
        assert_eq!(canal_audit(crate::provenance::SCAN), "scan");
        assert_eq!(canal_audit(crate::provenance::FICHIER), "claude_mcp");
        // Toute source inédite passe par « manuel » : le CHECK fermé n'a pas de
        // place pour elle, et inventer une valeur ferait échouer l'insertion.
        assert_eq!(canal_audit("courriel"), "manuel");
        assert_eq!(canal_audit(crate::provenance::SAISIE), "manuel");
    }
}
