//! Le téléphone **lit** le coffre, à la demande (`vault::lecture`).
//!
//! Ces commandes ne passent que par la porte Tailscale, parce qu'elles
//! dépendent de l'appareil qui les appelle : sa clé de lecture, son nom dans
//! le journal. Elles ne sont donc pas dans le répartiteur commun, qui ne
//! connaît que des capacités.
//!
//! ```text
//! enregistrer_cle_lecture { cle }          la clé publique du Keystore de l'app
//! cles_lisibles { projetId }               les noms des clés, et lesquelles se lisent
//! lire_secret { projetId, cle }            la valeur, scellée pour cet appareil
//! ```
// SECURITY: une valeur ne sort que scellée pour la clé de l'appareil qui la
// demande, enregistrée par lui avec son jeton ; une clé « machine seulement »
// ne sort jamais ; un appareil révoqué n'est plus authentifié. Chaque lecture
// est journalisée — l'action, jamais la valeur (`security.md` n° 2).

use serde::Deserialize;
use serde_json::{json, Value};
use solo_core::appareil::{self, Appareil};
use solo_core::db::Db;
use solo_core::error::AppResult;
use solo_core::vault::{lecture, sceau, service as coffre};

/// Les commandes de lecture, servies seulement à un appareil.
pub const COMMANDES: &[&str] = &["enregistrer_cle_lecture", "cles_lisibles", "lire_secret"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjetCle {
    #[serde(alias = "projet_id")]
    projet_id: i64,
    cle: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Projet {
    #[serde(alias = "projet_id")]
    projet_id: i64,
}

#[derive(Deserialize)]
struct Cle {
    cle: String,
}

fn args<T: for<'de> Deserialize<'de>>(v: Value) -> AppResult<T> {
    serde_json::from_value(v).map_err(|e| anyhow::anyhow!("arguments invalides : {e}").into())
}

pub async fn traiter(db: &Db, qui: &Appareil, commande: &str, a: Value) -> AppResult<Value> {
    match commande {
        "enregistrer_cle_lecture" => {
            let a: Cle = args(a)?;
            lecture::cle_publique(&a.cle)?;
            appareil::definir_cle_lecture(db, qui.id, &a.cle).await?;
            println!("clé de lecture enregistrée pour l'appareil « {} »", qui.nom);
            Ok(json!(true))
        }
        "cles_lisibles" => {
            let a: Projet = args(a)?;
            let cles: Vec<Value> = coffre::lister_secrets(db, a.projet_id)
                .await?
                .into_iter()
                .map(|s| json!({ "cle": s.cle, "libelle": s.libelle, "lisible": !s.machine_seulement }))
                .collect();
            let enregistree = appareil::cle_lecture(db, qui.id).await?.is_some();
            Ok(json!({ "cleEnregistree": enregistree, "cles": cles }))
        }
        "lire_secret" => {
            let a: ProjetCle = args(a)?;
            let spki = appareil::cle_lecture(db, qui.id).await?.ok_or_else(|| {
                anyhow::anyhow!("cet appareil n'a pas de clé de lecture : rouvre l'app pour la créer.")
            })?;
            if !coffre::lisible_par_appareil(db, a.projet_id, &a.cle).await? {
                return Err(anyhow::anyhow!(
                    "« {} » ne se lit pas au téléphone : absente du coffre, ou gardée sur la machine.",
                    a.cle
                )
                .into());
            }
            let valeur = coffre::obtenir_secret(db, a.projet_id, &a.cle).await?;
            let scelle = lecture::sceller(&spki, &valeur, &sceau::contexte(a.projet_id, &a.cle))?;
            println!(
                "secret « {} » du projet {} lu par l'appareil « {} »",
                a.cle, a.projet_id, qui.nom
            );
            Ok(serde_json::to_value(scelle).map_err(anyhow::Error::from)?)
        }
        autre => Err(anyhow::anyhow!("commande inconnue : {autre}").into()),
    }
}
