//! **Adaptateur d'entrée « fichier »** — tâche d'idéation
//! `archi-id-decouplage-chemin`.
//!
//! « Ramener la dérivation du type et de la clé depuis le chemin au rang de
//! simple **adaptateur d'entrée**, au lieu d'une règle du modèle. C'est ce qui
//! autorise une source sans nom de fichier à entrer sans exception ni
//! contournement. »
//!
//! Tout ce qui sait qu'un `.md` vit dans un dossier est ici, et **nulle part
//! ailleurs** : la dérivation `chemin → (type, cle)`, le parcours récursif, le
//! miroir d'un dossier, le traitement particulier de `secrets.md`.
//!
//! Le module voisin `connaissance` ne connaît plus que des éléments : un type,
//! une clé facultative, une valeur, une provenance. Il ne mentionne plus
//! `Path` — et un test de session le vérifie, parce qu'une règle de structure
//! qu'on ne mesure pas revient toujours par la porte de derrière.
//!
//! Le jour où Solo lira un tableur ou une boîte de courriels, ce fichier aura
//! un frère ; le modèle, lui, ne bougera pas.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::db::Db;
use crate::error::AppResult;
use crate::provenance::Provenance;

use super::connaissance::{extraire_cle, parse_fichier_solo, resoudre_relations, BlocParse};
// Depuis `archi-adaptateur-contrat`, cet adaptateur ne persiste plus rien
// lui-même : il **présente un lot** à la porte commune. Tout ce qu'il sait faire,
// c'est traduire un fichier en entrants.
use super::entree::{admettre, Lot};

// ── Contrat `.solo/` : type dérivé du chemin ────────────────────────────────

/// Dossiers dont le nom de fichier est une donnée variable (→ devient la `cle`).
/// Cf. .claude/design/solo-contract.md §2.
// La liste des dossiers-collections vivait ici, figée dans le binaire. Elle est
// devenue de la donnée : registre `collection` (cf. `crate::registre` et la
// tâche `archi-registre-modules`). En ajouter un ne recompile plus rien.

/// Dérive `(type_code, cle)` du chemin d'un fichier **relatif à `.solo/`**.
/// La `cle` est **toujours** le nom de fichier : un fichier `.solo/` a une
/// identité stable `(projet, type, cle)` → ré-ingérer dédoublonne (upsert) au
/// lieu de dupliquer. Cf. .claude/design/solo-contract.md §2.
fn type_depuis_chemin(rel: &Path, collections: &[String]) -> (String, Option<String>) {
    let sans_ext = rel.with_extension("");
    let segments: Vec<String> = sans_ext
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(s) => Some(s.to_string_lossy().to_lowercase()),
            _ => None,
        })
        .collect();

    match segments.split_last() {
        None => ("inconnu".to_string(), None),
        Some((fichier, dossiers)) => {
            let cle = Some(fichier.clone());
            if dossiers.is_empty() {
                // Fichier racine (ex. `fiche.md`) → type = nom de fichier.
                (fichier.clone(), cle)
            } else {
                let dossier = dossiers.join("-");
                if collections.iter().any(|c| c == &dossier) {
                    // Dossier-collection : type = dossier, cle = fichier (date).
                    (dossier, cle)
                } else {
                    // Fichier fixe : type = chemin complet, cle = fichier.
                    (segments.join("-"), cle)
                }
            }
        }
    }
}

/// Lit un fichier `.solo/`, dérive son type de son chemin **relatif à `.solo/`**,
/// le parse et l'ingère comme **un élément racine** (+ enfants `:::`).
pub async fn ingerer_fichier(
    db: &Db,
    projet_id: i64,
    rel: &Path,
    abs: &Path,
    // Chargé une fois par lot par l'appelant : une requête par fichier serait du
    // gaspillage sur un projet qui en compte des centaines.
    collections: &[String],
) -> AppResult<i64> {
    let contenu = std::fs::read_to_string(abs).map_err(anyhow::Error::from)?;
    let (type_code, cle_chemin) = type_depuis_chemin(rel, collections);
    let (mut props, corps, enfants) = parse_fichier_solo(&contenu);

    // `secrets.md` : ingestion AUTOMATIQUE des secrets → **vault** (chiffrés). Les
    // valeurs sont retirées du fichier et de la base : seule la référence reste.
    if type_code == "secrets" {
        props = traiter_secrets(db, projet_id, abs, props).await?;
    }
    // SECURITY: on ne stocke jamais le contenu brut d'un fichier de secrets dans
    // `ingestion.charge_brute` (il contiendrait les valeurs en clair).
    const SECRETS_REDACTED: &str = "secrets ingérés dans le vault (valeurs non stockées en clair)";
    let charge_brute: &str = if type_code == "secrets" {
        SECRETS_REDACTED
    } else {
        &contenu
    };

    // La cle du chemin (collection) prime ; sinon un `code:` en props.
    let cle = cle_chemin.or_else(|| extraire_cle(&props));
    let racine = BlocParse {
        type_code,
        cle,
        props,
        corps,
        enfants,
    };
    // Le chemin relatif devient un simple repère : utile à relire, sans plus
    // aucun rôle d'identité depuis `archi-id-interne`.
    let provenance = Provenance::fichier(rel.to_string_lossy().replace('\\', "/"));
    // Un fichier `.solo/` = **une** racine ; c'est une propriété de cette source,
    // pas une règle du modèle — le contrat, lui, accepte N racines par entrée.
    let lot = Lot::nouveau(provenance, "markdown")
        .avec_charge(charge_brute)
        .avec_elements(vec![racine.en_entrant()]);
    let admission = admettre(db, projet_id, &lot).await?;
    Ok(admission.ingestion_id)
}

/// Vault + redaction des secrets déclarés dans `secrets.md` (front-matter
/// `secrets: [{cle, libelle, valeur}]`). Pour chaque valeur non vide : chiffrée
/// dans le vault, puis **effacée** du fichier et des props persistées (référence
/// seule). Ré-ingérer un fichier déjà redacté est idempotent (valeurs vides ignorées).
// SECURITY: la valeur ne vit qu'en mémoire le temps de l'appel au vault ; elle
// n'est jamais persistée en clair (ni fichier, ni base). Cf. security.md.
async fn traiter_secrets(db: &Db, projet_id: i64, abs: &Path, props: Value) -> AppResult<Value> {
    let mut secrets = props
        .get("secrets")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut redacte = false;
    for s in secrets.iter_mut() {
        let cle = s.get("cle").and_then(|v| v.as_str()).map(str::to_string);
        let valeur = s.get("valeur").and_then(|v| v.as_str()).map(str::to_string);
        if let (Some(cle), Some(valeur)) = (cle, valeur) {
            if !valeur.is_empty() {
                let libelle = s.get("libelle").and_then(|v| v.as_str());
                crate::vault::service::definir_secret(db, projet_id, &cle, libelle, &valeur).await?;
                if let Some(obj) = s.as_object_mut() {
                    obj.insert("valeur".into(), Value::String(String::new()));
                    obj.insert("en_vault".into(), Value::Bool(true));
                    redacte = true;
                }
            }
        }
    }

    // Réécrit `secrets.md` avec les valeurs effacées (secrets désormais au vault).
    if redacte {
        reecrire_secrets_fichier(abs, &secrets)?;
    }

    let mut sortie = props;
    if let Some(obj) = sortie.as_object_mut() {
        obj.insert("secrets".into(), Value::Array(secrets));
    }
    Ok(sortie)
}

/// Regénère `secrets.md` avec les valeurs effacées (référence seule). Le fichier
/// est structuré (pas de prose libre à préserver).
fn reecrire_secrets_fichier(abs: &Path, secrets: &[Value]) -> AppResult<()> {
    let mut yaml = String::from("secrets:\n");
    for s in secrets {
        let cle = s.get("cle").and_then(|v| v.as_str()).unwrap_or("");
        let libelle = s.get("libelle").and_then(|v| v.as_str()).unwrap_or("");
        yaml.push_str(&format!(
            "  - {{ cle: {cle}, libelle: \"{libelle}\", valeur: \"\", en_vault: true }}\n"
        ));
    }
    let contenu = format!(
        "---\n{yaml}---\n\n# Secrets du projet\n\nLes valeurs ont été **chiffrées dans le vault** de Solo \
         à l'ingestion (keyring OS + AES-256-GCM) puis effacées ici. Renseigne une `valeur` non vide \
         pour (re)chiffrer un secret, puis synchronise.\n"
    );
    std::fs::write(abs, contenu).map_err(anyhow::Error::from)?;
    Ok(())
}

/// Ingère un fichier `.solo/` donné par son **chemin absolu** : le chemin relatif
/// (qui détermine le type) est calculé vis-à-vis du `.solo/` du projet.
pub async fn ingerer_fichier_chemin(
    db: &Db,
    projet_id: i64,
    chemin: &str,
) -> AppResult<i64> {
    let racine: String = sqlx::query_scalar("SELECT chemin FROM projet WHERE id = ?")
        .bind(projet_id)
        .fetch_one(db)
        .await?;
    let base = Path::new(&racine).join(".solo");
    let abs = Path::new(chemin);
    let rel = abs.strip_prefix(&base).unwrap_or(abs);
    let collections = crate::registre::codes(db, crate::registre::COLLECTION).await?;
    ingerer_fichier(db, projet_id, rel, abs, &collections).await
}

/// Cherche récursivement les fichiers `.md` et `.svg` sous `dir`.
/// Un fichier de `.solo/notes/`.
fn est_une_note(rel: &Path) -> bool {
    rel.components().next().is_some_and(|c| c.as_os_str() == super::notes::DOSSIER_NOTES)
}

fn trouver_fichiers(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(trouver_fichiers(&p));
            } else if p.extension().is_some_and(|x| x == "md" || x == "svg") {
                out.push(p);
            }
        }
    }
    out
}

/// Ingère toute la connaissance d'un projet depuis son dossier `.solo/` (le
/// chemin du projet est connu — on ne le demande pas). Renvoie le nombre de
/// fichiers ingérés.
pub async fn ingerer_projet(db: &Db, projet_id: i64) -> AppResult<u32> {
    let chemin: String = sqlx::query_scalar("SELECT chemin FROM projet WHERE id = ?")
        .bind(projet_id)
        .fetch_one(db)
        .await?;
    let base = Path::new(&chemin).join(".solo");

    let collections = crate::registre::codes(db, crate::registre::COLLECTION).await?;
    let mut n = 0;
    for f in trouver_fichiers(&base) {
        let rel = f.strip_prefix(&base).unwrap_or(&f);
        // Les notes ont leur synchronisation à trois voies (`notes.rs`) : relues
        // ici sans comparer, elles écraseraient une note pas encore envoyée.
        if est_une_note(rel) {
            continue;
        }
        ingerer_fichier(db, projet_id, rel, &f, &collections).await?;
        n += 1;
    }
    // Tous les éléments (donc toutes les `cle`) sont en base : on peut résoudre
    // les relations transverses écrites par Claude (module Idéation).
    resoudre_relations(db, projet_id).await?;
    Ok(n)
}

/// Ingère **uniquement** une catégorie (sous-dossier de `.solo/`, ex. `stack`,
/// `db`, `git`…) : synchro ciblée pour la page d'une catégorie, sans toucher au
/// reste. Le `categorie` est traité comme un segment de chemin (pas de remontée).
pub async fn ingerer_categorie(db: &Db, projet_id: i64, categorie: &str) -> AppResult<u32> {
    // Garde-fou : un seul segment simple (évite `..`, séparateurs, chemins absolus).
    if categorie.is_empty()
        || categorie.contains(['/', '\\'])
        || categorie.contains("..")
    {
        return Err(anyhow::anyhow!("catégorie invalide : {categorie}").into());
    }
    if categorie == super::notes::DOSSIER_NOTES {
        // Le miroir purgerait les notes écrites dans Solo et pas encore envoyées.
        return Err(anyhow::anyhow!(
            "les notes se synchronisent par Documents › Notes (à trois voies), pas comme une catégorie"
        )
        .into());
    }
    let chemin: String = sqlx::query_scalar("SELECT chemin FROM projet WHERE id = ?")
        .bind(projet_id)
        .fetch_one(db)
        .await?;
    let base = Path::new(&chemin).join(".solo");
    let dossier = base.join(categorie);

    // MIROIR DU DOSSIER : on purge d'abord tous les éléments de la catégorie, puis
    // on ré-ingère les fichiers présents. Sinon un fichier renommé/supprimé, ou un
    // bloc dont le `type_code` change, laisserait un orphelin en base (l'upsert par
    // (projet, type, cle) ne nettoie que le fichier ré-ingéré, pas les disparus).
    // Les `type_code` d'une catégorie `<cat>` sont `<cat>` (fichier racine) ou
    // `<cat>-…` (sous-chemins/collections). CASCADE supprime les enfants.
    purger_categorie(db, projet_id, categorie).await?;

    let collections = crate::registre::codes(db, crate::registre::COLLECTION).await?;
    let mut n = 0;
    // Le fichier racine de la catégorie (`.solo/fiche.md` pour `fiche`) porte le
    // type `<cat>` : la purge ci-dessus l'a retiré, il faut donc le relire aussi.
    // Sans lui, synchroniser la catégorie `fiche` effaçait la fiche.
    let racine = base.join(format!("{categorie}.md"));
    if racine.is_file() {
        let rel = racine.strip_prefix(&base).unwrap_or(&racine);
        ingerer_fichier(db, projet_id, rel, &racine, &collections).await?;
        n += 1;
    }
    for f in trouver_fichiers(&dossier) {
        // `rel` reste relatif à `.solo/` pour que le type dérive du chemin complet.
        let rel = f.strip_prefix(&base).unwrap_or(&f);
        ingerer_fichier(db, projet_id, rel, &f, &collections).await?;
        n += 1;
    }
    Ok(n)
}

/// Supprime tous les éléments racines d'une catégorie (`type_code` = `<cat>` ou
/// `<cat>-…`) pour un projet — les enfants partent en CASCADE. Sert au « miroir du
/// dossier » de la synchro ciblée. Ne touche qu'aux racines (`parent_id IS NULL`)
/// pour ne pas heurter la contrainte FK sur les enfants.
async fn purger_categorie(db: &Db, projet_id: i64, categorie: &str) -> AppResult<()> {
    let prefixe = format!("{categorie}-%");
    sqlx::query(
        "DELETE FROM element_connaissance \
         WHERE projet_id = ? AND parent_id IS NULL AND type_id IN ( \
           SELECT id FROM type_connaissance WHERE code = ? OR code LIKE ? \
         )",
    )
    .bind(projet_id)
    .bind(categorie)
    .bind(&prefixe)
    .execute(db)
    .await?;
    Ok(())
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
            "INSERT INTO projet (nom, chemin, source_detection, uid)              VALUES ('p', '/tmp/p', 'manuel', ?)",
        )
        .bind(crate::identite::nouvel_uid())
        .execute(pool)
        .await
        .unwrap();
        res.last_insert_rowid()
    }

    #[tokio::test]
    async fn type_depuis_chemin_regles() {
        // Le registre remplace la constante : on lit les collections en base,
        // ce qui vérifie du même coup que la migration sème les bonnes valeurs.
        let pool = pool_test().await;
        let collections = crate::registre::codes(&pool, crate::registre::COLLECTION)
            .await
            .unwrap();
        let cas: &[(&str, &str, Option<&str>)] = &[
            ("fiche.md", "fiche", Some("fiche")),
            ("git/branchs.md", "git-branchs", Some("branchs")),
            ("git/ci-cd.md", "git-ci-cd", Some("ci-cd")),
            ("stack/technologie.md", "stack-technologie", Some("technologie")),
            ("architecture/routage.svg", "architecture-routage", Some("routage")),
            ("script/lancement.md", "script-lancement", Some("lancement")),
            ("activite/2026-04-01.md", "activite", Some("2026-04-01")),
            ("db/backup/2026-01-01.md", "db-backup", Some("2026-01-01")),
            // Module Idéation : collections (nom de fichier = donnée variable).
            ("idee/ishikawa/perf-lente.md", "idee-ishikawa", Some("perf-lente")),
            ("idee/triz/cache-absent.md", "idee-triz", Some("cache-absent")),
            ("idee/how-how/mise-en-cache.md", "idee-how-how", Some("mise-en-cache")),
            // Rétro-compat : les anciens fichiers fixes à plat (dossier `idee`
            // seul, hors COLLECTIONS) → type = chemin complet, cle = nom.
            ("idee/mindmap.md", "idee-mindmap", Some("mindmap")),
            ("idee/clusters.md", "idee-clusters", Some("clusters")),
            ("idee/domaines.md", "idee-domaines", Some("domaines")),
            ("idee/techno.md", "idee-techno", Some("techno")),
            // Idéations nommées : mindmap/domaines/techno deviennent des collections
            // (dossier `idee-<x>` ∈ COLLECTIONS → type = dossier, cle = fichier).
            ("idee/mindmap/general.md", "idee-mindmap", Some("general")),
            ("idee/mindmap/technique.md", "idee-mindmap", Some("technique")),
            ("idee/domaines/fasogame.md", "idee-domaines", Some("fasogame")),
            ("idee/techno/fasogame.md", "idee-techno", Some("fasogame")),
            // Workflow = collection (un fichier par thème) : type = dossier, cle = fichier.
            ("idee/workflow/paiement.md", "idee-workflow", Some("paiement")),
        ];
        for (chemin, type_attendu, cle_attendue) in cas {
            let (t, c) = type_depuis_chemin(Path::new(chemin), &collections);
            assert_eq!(&t, type_attendu, "type pour {chemin}");
            assert_eq!(c.as_deref(), *cle_attendue, "cle pour {chemin}");
        }
        pool.close().await;
    }

    #[tokio::test]
    async fn ingerer_fichier_derive_le_type_du_chemin() {
        let pool = pool_test().await;
        let pid = creer_projet_test(&pool).await;

        let n = COMPTEUR.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir()
            .join(format!("solo_ingf_{}_{}", std::process::id(), n))
            .join(".solo");
        let dir = base.join("git");
        std::fs::create_dir_all(&dir).unwrap();
        let abs = dir.join("branchs.md");
        std::fs::write(
            &abs,
            "---\ndefaut: main\n---\n\nBranche **main** active.\n\n::: note\n---\ncode: n1\n---\nun enfant\n:::\n",
        )
        .unwrap();

        let rel = abs.strip_prefix(&base).unwrap();
        let collections = crate::registre::codes(&pool, crate::registre::COLLECTION)
            .await
            .unwrap();
        ingerer_fichier(&pool, pid, rel, &abs, &collections).await.unwrap();

        // Élément racine : type dérivé du chemin, pas de parent.
        let racine: (String, Option<String>) = sqlx::query_as(
            "SELECT t.code, e.cle FROM element_connaissance e \
             JOIN type_connaissance t ON t.id = e.type_id \
             WHERE e.projet_id = ? AND e.parent_id IS NULL",
        )
        .bind(pid)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(racine.0, "git-branchs");
        assert_eq!(racine.1.as_deref(), Some("branchs"));

        // Le bloc `:::` interne devient un enfant.
        let enfants: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM element_connaissance WHERE projet_id = ? AND parent_id IS NOT NULL",
        )
        .bind(pid)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(enfants, 1);

        // Ré-ingérer le MÊME fichier ne doit pas dupliquer (racine ni enfant).
        let collections = crate::registre::codes(&pool, crate::registre::COLLECTION)
            .await
            .unwrap();
        ingerer_fichier(&pool, pid, rel, &abs, &collections).await.unwrap();
        let total: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM element_connaissance WHERE projet_id = ?")
                .bind(pid)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(total, 2); // 1 racine + 1 enfant, inchangé

        pool.close().await;
    }

    /// Vérifie que les exemples réels `.solo/idee/` du repo s'ingèrent et que
    /// leurs relations transverses se résolvent. Sert de garde sur le contrat.
    #[tokio::test]
    async fn exemples_idee_du_repo_singerent() {
        // Racine du repo = deux niveaux au-dessus de `crates/solo-core`
        // (CARGO_MANIFEST_DIR).
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let repo = manifest.parent().and_then(|p| p.parent()).unwrap();
        let base_idee = repo.join(".solo").join("idee");
        if !base_idee.exists() {
            return; // exemples absents (pas grave hors du repo) → test neutre
        }

        let pool = pool_test().await;
        let pid = creer_projet_test(&pool).await;
        // On pointe le projet sur la racine du repo pour que `.solo/` soit trouvé.
        sqlx::query("UPDATE projet SET chemin = ? WHERE id = ?")
            .bind(repo.to_string_lossy().to_string())
            .bind(pid)
            .execute(&pool)
            .await
            .unwrap();

        let n = ingerer_categorie(&pool, pid, "idee").await.unwrap();
        assert!(n >= 5, "au moins 5 fichiers d'idéation ingérés, eu {n}");

        // Relations transverses (`resout`, `depend_de`…) : on vérifie qu'elles se
        // résolvent, pas leur nombre exact — celui-ci suit le contenu réel de
        // `.solo/idee/`, qui grossit à chaque idéation. Un seuil bas garde le
        // test utile (une régression du résolveur tombe à 0) sans le rendre
        // dépendant de la dernière idéation écrite.
        let liens = resoudre_relations(&pool, pid).await.unwrap();
        assert!(liens >= 5, "au moins 5 relations transverses résolues, eu {liens}");

        pool.close().await;
    }

}
