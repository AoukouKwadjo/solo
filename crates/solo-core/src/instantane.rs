//! **L'instantané** : ce qui voyage, copié d'une traite dans une base neuve.
//!
//! Le téléphone garde une copie de la base pour être complet hors connexion.
//! Cette copie ne se fabrique **pas** en retirant ce qui ne doit pas sortir — un
//! oubli suffirait à laisser partir le coffre — mais en **ajoutant** ce qui
//! voyage à une base vide, créée par les migrations : les tables de
//! [`extraction::perimetre`] (S41, `security.md` n° 8), et rien d'autre.
//!
//! Une seule exception, décidée le 2026-12-04 (option A du hors-ligne) : les
//! **notes**. Elles vivent dans `ingestion.charge_brute` (décision n° 11), table
//! classée « dérivé » parce que la charge brute peut contenir n'importe quoi.
//! Ne voyage que la **dernière** ingestion de chaque note — repère
//! `notes/<code>.md` — et aucune autre ligne de cette table : un test le tient.
//!
//! Puis les éléments de type confidentiel (registre `type-confidentiel`) sont
//! retirés, avec toute leur descendance.
//!
//! Le cœur ne nomme aucun emplacement : l'appelant crée la base cible (par
//! [`crate::db::connect`], qui la migre) et passe son chemin.

use std::path::Path;

use serde::Serialize;

use crate::db::Db;
use crate::error::AppResult;
use crate::extraction::{self, REGISTRE_TYPE_CONFIDENTIEL};

/// Une table non durable dont une partie voyage quand même.
pub struct Exception {
    pub table: &'static str,
    /// La condition SQL des lignes qui voyagent (sur la table source).
    pub garder: &'static str,
    pub raison: &'static str,
}

/// Les exceptions au périmètre. Comme [`extraction::CLASSEMENT`], c'est un
/// `const` : élargir demande de modifier ce fichier, donc du code relu.
pub const EXCEPTIONS: &[Exception] = &[Exception {
    table: "ingestion",
    garder: "repere LIKE 'notes/%' AND id IN \
             (SELECT MAX(id) FROM ingestion WHERE repere LIKE 'notes/%' GROUP BY projet_id, repere)",
    raison: "les notes du développeur, lisibles hors connexion (décidé le 2026-12-04) : \
             leur dernier état seulement, jamais une autre charge brute",
}];

/// Ce que la copie a pris.
#[derive(Debug, Clone, Serialize)]
pub struct Rapport {
    pub tables: usize,
    pub lignes: i64,
    /// Éléments de type confidentiel (et leurs descendants) laissés sur la machine.
    pub confidentiels_retires: i64,
}

/// Les colonnes d'une table, dans l'ordre, telles que la **source** les a.
async fn colonnes(c: &mut sqlx::SqliteConnection, base: &str, table: &str) -> AppResult<Vec<String>> {
    let lignes: Vec<(i64, String, String, i64, Option<String>, i64)> =
        sqlx::query_as(&format!("PRAGMA {base}.table_info(\"{table}\")")).fetch_all(&mut *c).await?;
    Ok(lignes.into_iter().map(|l| l.1).collect())
}

/// Copie ce qui voyage de `source` vers la base (déjà migrée) de `cible`.
///
/// La cible est vidée de ce que ses migrations y ont semé avant de recevoir la
/// source : une copie dit l'état de la machine, pas celui d'une base neuve.
pub async fn copier(source: &Db, cible: &Path) -> AppResult<Rapport> {
    let mut c = source.acquire().await?;
    // L'intégrité référentielle est par connexion : une ligne copiée peut
    // pointer vers une table qui ne voyage pas (un élément vers son ingestion).
    sqlx::query("PRAGMA foreign_keys = OFF").execute(&mut *c).await?;
    sqlx::query("ATTACH DATABASE ? AS cible")
        .bind(cible.to_string_lossy().to_string())
        .execute(&mut *c)
        .await?;
    let resultat = remplir(&mut c, source).await;
    // Rendue au pool telle qu'on l'a prise, même après une erreur.
    let detache = sqlx::query("DETACH DATABASE cible").execute(&mut *c).await;
    sqlx::query("PRAGMA foreign_keys = ON").execute(&mut *c).await?;
    detache?;
    resultat
}

async fn remplir(c: &mut sqlx::SqliteConnection, source: &Db) -> AppResult<Rapport> {
    // Un seul fichier, sans journal à côté : c'est lui qu'on envoie.
    sqlx::query("PRAGMA cible.journal_mode = DELETE").execute(&mut *c).await?;
    let mut rapport = Rapport { tables: 0, lignes: 0, confidentiels_retires: 0 };

    for table in extraction::perimetre() {
        rapport.lignes += copier_table(c, table, None).await?;
        rapport.tables += 1;
    }
    for e in EXCEPTIONS {
        rapport.lignes += copier_table(c, e.table, Some(e.garder)).await?;
        rapport.tables += 1;
    }

    let confidentiels = crate::registre::codes(source, REGISTRE_TYPE_CONFIDENTIEL).await?;
    if !confidentiels.is_empty() {
        let marques = vec!["?"; confidentiels.len()].join(", ");
        let sql = format!(
            "DELETE FROM cible.element_connaissance WHERE id IN ( \
               WITH RECURSIVE x(id) AS ( \
                 SELECT e.id FROM cible.element_connaissance e \
                 JOIN cible.type_connaissance t ON t.id = e.type_id \
                 WHERE t.code IN ({marques}) \
                 UNION SELECT e.id FROM cible.element_connaissance e JOIN x ON e.parent_id = x.id \
               ) SELECT id FROM x)"
        );
        let mut q = sqlx::query(&sql);
        for code in &confidentiels {
            q = q.bind(code);
        }
        rapport.confidentiels_retires = q.execute(&mut *c).await?.rows_affected() as i64;
    }
    Ok(rapport)
}

/// Vide la table de la cible, puis y copie celle de la source (filtrée).
async fn copier_table(c: &mut sqlx::SqliteConnection, table: &str, filtre: Option<&str>) -> AppResult<i64> {
    let cols = colonnes(c, "main", table).await?;
    if cols.is_empty() {
        return Err(anyhow::anyhow!("table « {table} » absente de la base source").into());
    }
    let cibles = colonnes(c, "cible", table).await?;
    // Une colonne que la cible n'a pas (source plus récente que les migrations
    // de la cible) ne peut pas être copiée : on prend les colonnes communes.
    let liste = cols
        .iter()
        .filter(|x| cibles.contains(x))
        .map(|x| format!("\"{x}\""))
        .collect::<Vec<_>>()
        .join(", ");
    sqlx::query(&format!("DELETE FROM cible.\"{table}\"")).execute(&mut *c).await?;
    let filtre = filtre.map(|f| format!(" WHERE {f}")).unwrap_or_default();
    let r = sqlx::query(&format!(
        "INSERT INTO cible.\"{table}\" ({liste}) SELECT {liste} FROM main.\"{table}\"{filtre}"
    ))
    .execute(&mut *c)
    .await?;
    Ok(r.rows_affected() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extraction::Nature;

    async fn base_cible() -> (std::path::PathBuf, Db) {
        let dir = std::env::temp_dir().join(format!("solo_instantane_{}", crate::identite::nouvel_uid()));
        std::fs::create_dir_all(&dir).unwrap();
        let chemin = dir.join("copie.db");
        let db = crate::db::connect(&chemin).await.unwrap();
        db.close().await;
        (chemin, db)
    }

    async fn compter(db: &Db, table: &str) -> i64 {
        sqlx::query_scalar(&format!("SELECT COUNT(*) FROM \"{table}\"")).fetch_one(db).await.unwrap()
    }

    /// Le cœur de la tâche : **rien de ce qui ne voyage pas n'est dans la copie**,
    /// et ce qui voyage y est entier.
    #[tokio::test]
    async fn seul_le_perimetre_voyage() {
        let source = crate::db::connect_test().await;
        let p = crate::projects::service::creer_projet(
            &source,
            &crate::projects::model::NouveauProjet {
                nom: "P".into(),
                chemin: "/tmp/p-instantane".into(),
                type_projet: None,
                description: None,
            },
        )
        .await
        .unwrap();
        // Un secret, un appareil, une commande en attente : rien ne doit sortir.
        sqlx::query("INSERT INTO vault_secret (projet_id, cle, nonce, chiffre) VALUES (?, 'K', 'n', 'c')")
            .bind(p.id)
            .execute(&source)
            .await
            .ok();
        crate::appareil::jumeler(&source, "téléphone").await.unwrap();
        // Une note, enregistrée deux fois : seule la dernière ingestion voyage.
        crate::projects::service::enregistrer_note(&source, p.id, None, "Idée", "première").await.unwrap();
        let n = crate::projects::service::enregistrer_note(&source, p.id, Some("idee"), "Idée", "seconde")
            .await
            .unwrap();
        assert_eq!(n.code, "idee");
        // Une autre charge brute, qui ne doit pas sortir.
        crate::projects::service::ingerer_element(
            &source,
            p.id,
            "note",
            Some("n1"),
            &serde_json::json!({ "props": {}, "corps": "x" }),
            &crate::provenance::Provenance::saisie(),
        )
        .await
        .unwrap();

        let (chemin, _) = base_cible().await;
        let rapport = copier(&source, &chemin).await.unwrap();
        assert_eq!(rapport.tables, extraction::perimetre().len() + EXCEPTIONS.len());

        let copie = crate::db::connect(&chemin).await.unwrap();
        for c in extraction::CLASSEMENT {
            let n = compter(&copie, c.table).await;
            match c.nature {
                Nature::Durable => {
                    assert_eq!(n, compter(&source, c.table).await, "{} copiée en entier", c.table)
                }
                _ if EXCEPTIONS.iter().any(|e| e.table == c.table) => {}
                // Le journal et l'horloge de la copie sont les siens (migrations).
                _ if matches!(c.table, "journal" | "horloge") => {}
                _ => assert_eq!(n, 0, "« {} » ({:?}) ne doit pas voyager", c.table, c.nature),
            }
        }
        let reperes: Vec<String> = sqlx::query_scalar("SELECT COALESCE(repere, '') FROM ingestion")
            .fetch_all(&copie)
            .await
            .unwrap();
        assert_eq!(reperes, ["notes/idee.md"], "une ligne par note, et rien d'autre");
        let note = crate::projects::service::obtenir_note(&copie, p.id, "idee").await.unwrap().unwrap();
        assert_eq!(note.corps, "seconde");
    }

    #[tokio::test]
    async fn les_types_confidentiels_restent_sur_la_machine() {
        let source = crate::db::connect_test().await;
        let p = crate::projects::service::creer_projet(
            &source,
            &crate::projects::model::NouveauProjet {
                nom: "Q".into(),
                chemin: "/tmp/q-instantane".into(),
                type_projet: None,
                description: None,
            },
        )
        .await
        .unwrap();
        crate::registre::definir(
            &source,
            &crate::registre::NouvelleEntree {
                registre: REGISTRE_TYPE_CONFIDENTIEL.into(),
                code: "secret-maison".into(),
                libelle: None,
                description: None,
                ordre: 0,
            },
        )
        .await
        .unwrap();
        crate::projects::service::ingerer_element(
            &source,
            p.id,
            "secret-maison",
            Some("s1"),
            &serde_json::json!({ "props": {}, "corps": "ne sort pas" }),
            &crate::provenance::Provenance::saisie(),
        )
        .await
        .unwrap();
        let (chemin, _) = base_cible().await;
        let r = copier(&source, &chemin).await.unwrap();
        assert!(r.confidentiels_retires >= 1);
        let copie = crate::db::connect(&chemin).await.unwrap();
        let restants: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM element_connaissance e JOIN type_connaissance t ON t.id = e.type_id \
             WHERE t.code = 'secret-maison'",
        )
        .fetch_one(&copie)
        .await
        .unwrap();
        assert_eq!(restants, 0);
    }
}
