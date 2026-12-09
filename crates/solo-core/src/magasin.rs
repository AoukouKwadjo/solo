//! Le contrat de magasin — tâche d'idéation `archi-magasin-contrat`.
//!
//! « Extraire du magasin le **strict nécessaire** — porter des éléments
//! canoniques, les retrouver filtrés, tenir un journal des transitions — et
//! n'exiger que cela, afin que **quatre implémentations** puissent le
//! satisfaire : le magasin du poste, le magasin en ligne, le magasin d'un
//! navigateur, et un relais réseau pour les appareils trop légers pour porter
//! une réplique. »
//!
//! ## Trois verbes, pas quatre
//!
//! ```text
//! porter    des éléments canoniques
//! retrouver ces éléments, filtrés
//! journal   ce qui a changé, depuis un rang
//! ```
//!
//! Chaque exigence supplémentaire ferme la porte à un magasin pauvre. Un
//! navigateur n'a pas de jointures, un relais réseau n'a pas de transactions —
//! et ce sont précisément les deux implémentations qui comptent pour la suite de
//! l'idéation. Le contrat s'arrête donc là où le plus pauvre s'arrête.
//!
//! ## Le critère, et il est brutal
//!
//! > « Si une couche supérieure sait à quel moteur elle parle, l'extraction a
//! > échoué. Le test est simple — **remplacer un magasin par un autre ne doit
//! > rien changer au-dessus**. »
//!
//! D'où la forme du test de session : **un seul corps de test**, exécuté contre
//! deux implémentations qui n'ont rien en commun (SQLite et une mémoire vive).
//! Si l'une passe et l'autre non, le contrat fuit.
//!
//! ## Ce qui reste au moteur
//!
//! Ce qu'un magasin sait faire au-delà lui reste propre, utilisable en interne
//! mais **invisible d'en haut**. `MagasinSqlite` fait bien plus que ces trois
//! verbes — tout le reste du cœur s'en sert directement aujourd'hui. La
//! migration des modules derrière le contrat est le travail de
//! `archi-coeur-portable` ; ce qui est acquis ici, c'est **le dénominateur
//! commun et sa preuve**.

use std::future::Future;
use std::pin::Pin;

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::AppResult;

/// Future boxée : le contrat doit être utilisable derrière un `dyn`, donc pas
/// d'`async fn` en trait (qui n'est pas sûre pour les objets).
pub type Boite<'a, T> = Pin<Box<dyn Future<Output = AppResult<T>> + Send + 'a>>;

/// Un élément, réduit à ce que **tout** magasin peut porter.
///
/// Pas d'identifiant local, pas de clé étrangère, pas d'horodatage imposé : un
/// magasin de navigateur n'a rien de tout cela. Ce qui voyage est l'`uid`
/// (`archi-id-interne`), qui ne dépend d'aucun magasin.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ElementCanonique {
    pub uid: String,
    pub projet_uid: String,
    pub type_code: String,
    pub cle: Option<String>,
    pub valeur: String,
    pub source: String,
}

/// Ce qu'on peut demander sans jointure ni sous-requête — donc ce qu'un magasin
/// pauvre sait faire.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FiltreElements {
    pub projet_uid: Option<String>,
    pub type_code: Option<String>,
    pub cle: Option<String>,
    pub limite: Option<usize>,
}

/// Une transition du journal.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Transition {
    /// Compteur **monotone par magasin** : c'est lui qui permet de demander
    /// « ce qui a changé depuis 47 » sans horloge partagée.
    pub rang: i64,
    pub uid: String,
    pub quoi: String,
    pub sujet: String,
    pub detail: String,
}

/// Genres de transitions du contrat. Ouvert : un magasin peut en journaliser
/// d'autres, personne au-dessus n'en dépend.
pub const ELEMENT_PORTE: &str = "element-porte";

/// **Le contrat.** Trois verbes, et rien d'autre.
pub trait Magasin: Send + Sync {
    /// Porte des éléments. Un `uid` déjà présent est **remplacé** : c'est la
    /// seule sémantique qu'un magasin sans transaction sait tenir.
    fn porter<'a>(&'a self, elements: &'a [ElementCanonique]) -> Boite<'a, usize>;

    /// Retrouve des éléments, filtrés par le magasin lui-même.
    fn retrouver<'a>(&'a self, filtre: &'a FiltreElements) -> Boite<'a, Vec<ElementCanonique>>;

    /// Ce qui a changé **après** ce rang. `None` = depuis le début.
    fn journal<'a>(&'a self, depuis: Option<i64>) -> Boite<'a, Vec<Transition>>;
}

// ── Implémentation 1 : le magasin du poste (SQLite) ─────────────────────────

/// Le magasin du poste. Sait bien plus que le contrat ; n'en expose que trois
/// verbes.
pub struct MagasinSqlite<'d> {
    db: &'d Db,
}

impl<'d> MagasinSqlite<'d> {
    pub fn nouveau(db: &'d Db) -> Self {
        Self { db }
    }
}

impl Magasin for MagasinSqlite<'_> {
    fn porter<'a>(&'a self, elements: &'a [ElementCanonique]) -> Boite<'a, usize> {
        Box::pin(async move {
            let mut n = 0;
            for e in elements {
                let projet_id: Option<i64> =
                    sqlx::query_scalar("SELECT id FROM projet WHERE uid = ?")
                        .bind(&e.projet_uid)
                        .fetch_optional(self.db)
                        .await?;
                let Some(projet_id) = projet_id else {
                    return Err(anyhow::anyhow!(
                        "projet inconnu : « {} ». Un élément ne peut pas être porté sans \
                         son projet.",
                        e.projet_uid
                    )
                    .into());
                };
                sqlx::query("INSERT OR IGNORE INTO type_connaissance (code, libelle) VALUES (?, ?)")
                    .bind(&e.type_code)
                    .bind(&e.type_code)
                    .execute(self.db)
                    .await?;
                let type_id: i64 =
                    sqlx::query_scalar("SELECT id FROM type_connaissance WHERE code = ?")
                        .bind(&e.type_code)
                        .fetch_one(self.db)
                        .await?;

                // Remplacement par `uid` : la seule sémantique qu'un magasin
                // sans transaction sait tenir.
                let existe: Option<i64> =
                    sqlx::query_scalar("SELECT id FROM element_connaissance WHERE uid = ?")
                        .bind(&e.uid)
                        .fetch_optional(self.db)
                        .await?;
                if let Some(id) = existe {
                    // Porter à l'identique n'est pas une transition
                    // (`archi-ingestion-incrementale`, S49) : le journal ne doit
                    // décrire que ce qui a changé, sinon chaque relecture
                    // réveille tout le monde pour rien.
                    let actuel: (String, Option<String>, String) = sqlx::query_as(
                        "SELECT valeur, cle, source FROM element_connaissance WHERE id = ?",
                    )
                    .bind(id)
                    .fetch_one(self.db)
                    .await?;
                    if actuel.0 == e.valeur && actuel.1 == e.cle && actuel.2 == e.source {
                        n += 1;
                        continue;
                    }
                    sqlx::query(
                        "UPDATE element_connaissance SET valeur = ?, cle = ?, source = ?, \
                         maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?",
                    )
                    .bind(&e.valeur)
                    .bind(&e.cle)
                    .bind(&e.source)
                    .bind(id)
                    .execute(self.db)
                    .await?;
                } else {
                    sqlx::query(
                        "INSERT INTO element_connaissance \
                         (projet_id, type_id, cle, valeur, uid, source) \
                         VALUES (?, ?, ?, ?, ?, ?)",
                    )
                    .bind(projet_id)
                    .bind(type_id)
                    .bind(&e.cle)
                    .bind(&e.valeur)
                    .bind(&e.uid)
                    .bind(&e.source)
                    .execute(self.db)
                    .await?;
                }

                sqlx::query("INSERT INTO journal (uid, quoi, sujet, detail) VALUES (?, ?, ?, ?)")
                    .bind(crate::identite::nouvel_uid())
                    .bind(ELEMENT_PORTE)
                    .bind(&e.uid)
                    .bind(format!("{} ({})", e.type_code, e.source))
                    .execute(self.db)
                    .await?;
                n += 1;
            }
            Ok(n)
        })
    }

    fn retrouver<'a>(&'a self, filtre: &'a FiltreElements) -> Boite<'a, Vec<ElementCanonique>> {
        Box::pin(async move {
            let lignes: Vec<(String, String, String, Option<String>, String, String)> =
                sqlx::query_as(
                    "SELECT e.uid, p.uid, t.code, e.cle, e.valeur, e.source \
                     FROM element_connaissance e \
                     JOIN projet p ON p.id = e.projet_id \
                     JOIN type_connaissance t ON t.id = e.type_id \
                     WHERE (? IS NULL OR p.uid = ?) \
                       AND (? IS NULL OR t.code = ?) \
                       AND (? IS NULL OR e.cle = ?) \
                     ORDER BY e.id",
                )
                .bind(&filtre.projet_uid)
                .bind(&filtre.projet_uid)
                .bind(&filtre.type_code)
                .bind(&filtre.type_code)
                .bind(&filtre.cle)
                .bind(&filtre.cle)
                .fetch_all(self.db)
                .await?;

            let mut sortie: Vec<ElementCanonique> = lignes
                .into_iter()
                .map(|(uid, projet_uid, type_code, cle, valeur, source)| ElementCanonique {
                    uid,
                    projet_uid,
                    type_code,
                    cle,
                    valeur,
                    source,
                })
                .collect();
            if let Some(max) = filtre.limite {
                sortie.truncate(max);
            }
            Ok(sortie)
        })
    }

    fn journal<'a>(&'a self, depuis: Option<i64>) -> Boite<'a, Vec<Transition>> {
        Box::pin(async move {
            let lignes: Vec<(i64, String, String, String, String)> = sqlx::query_as(
                "SELECT rang, uid, quoi, sujet, detail FROM journal \
                 WHERE rang > ? ORDER BY rang",
            )
            .bind(depuis.unwrap_or(0))
            .fetch_all(self.db)
            .await?;
            Ok(lignes
                .into_iter()
                .map(|(rang, uid, quoi, sujet, detail)| Transition {
                    rang,
                    uid,
                    quoi,
                    sujet,
                    detail,
                })
                .collect())
        })
    }
}

// ── Implémentation 2 : le magasin le plus pauvre possible ───────────────────

/// Un magasin en mémoire vive : ni base, ni fichier, ni jointure.
///
/// Sa raison d'être est le **test du contrat** : il n'a rien en commun avec
/// SQLite, donc si le même corps de test passe sur les deux, aucune couche
/// au-dessus ne peut savoir à quel moteur elle parle. C'est aussi la maquette du
/// magasin de navigateur, qui n'aura pas davantage de jointures.
#[derive(Default)]
pub struct MagasinMemoire {
    etat: std::sync::Mutex<EtatMemoire>,
}

#[derive(Default)]
struct EtatMemoire {
    elements: Vec<ElementCanonique>,
    journal: Vec<Transition>,
}

impl MagasinMemoire {
    pub fn nouveau() -> Self {
        Self::default()
    }
}

impl Magasin for MagasinMemoire {
    fn porter<'a>(&'a self, elements: &'a [ElementCanonique]) -> Boite<'a, usize> {
        Box::pin(async move {
            let mut etat = self
                .etat
                .lock()
                .map_err(|_| anyhow::anyhow!("magasin mémoire empoisonné"))?;
            for e in elements {
                // Porter à l'identique n'est pas une transition
                // (`archi-ingestion-incrementale`, S49) : le journal ne doit
                // décrire que ce qui a changé, sinon chaque relecture réveille
                // tout le monde pour rien.
                if let Some(place) = etat.elements.iter_mut().find(|x| x.uid == e.uid) {
                    if place == &e.clone() {
                        continue;
                    }
                    *place = e.clone();
                } else {
                    etat.elements.push(e.clone());
                }
                let rang = etat.journal.len() as i64 + 1;
                etat.journal.push(Transition {
                    rang,
                    uid: crate::identite::nouvel_uid(),
                    quoi: ELEMENT_PORTE.into(),
                    sujet: e.uid.clone(),
                    detail: format!("{} ({})", e.type_code, e.source),
                });
            }
            Ok(elements.len())
        })
    }

    fn retrouver<'a>(&'a self, filtre: &'a FiltreElements) -> Boite<'a, Vec<ElementCanonique>> {
        Box::pin(async move {
            let etat = self
                .etat
                .lock()
                .map_err(|_| anyhow::anyhow!("magasin mémoire empoisonné"))?;
            let garde = |e: &ElementCanonique| {
                filtre.projet_uid.as_ref().is_none_or(|v| &e.projet_uid == v)
                    && filtre.type_code.as_ref().is_none_or(|v| &e.type_code == v)
                    && filtre.cle.as_ref().is_none_or(|v| e.cle.as_ref() == Some(v))
            };
            let mut sortie: Vec<ElementCanonique> =
                etat.elements.iter().filter(|e| garde(e)).cloned().collect();
            if let Some(max) = filtre.limite {
                sortie.truncate(max);
            }
            Ok(sortie)
        })
    }

    fn journal<'a>(&'a self, depuis: Option<i64>) -> Boite<'a, Vec<Transition>> {
        Box::pin(async move {
            let etat = self
                .etat
                .lock()
                .map_err(|_| anyhow::anyhow!("magasin mémoire empoisonné"))?;
            let seuil = depuis.unwrap_or(0);
            Ok(etat
                .journal
                .iter()
                .filter(|t| t.rang > seuil)
                .cloned()
                .collect())
        })
    }
}
