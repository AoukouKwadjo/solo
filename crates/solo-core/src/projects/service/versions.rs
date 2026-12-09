//! **Les versions d'un fichier `.solo/`**, relues dans `ingestion.charge_brute`.
//!
//! Chaque synchronisation fait passer le fichier par la porte commune
//! (`entree::admettre`), qui en garde le contenu brut (décision n° 11). Une
//! version, c'est donc une ingestion dont le contenu diffère de la précédente :
//! synchroniser dix fois un fichier inchangé ne fait qu'**une** version.
//!
//! Rien n'est stocké de plus pour cela que le repère d'origine de l'ingestion
//! (migration 0049). Ce module ne fait que relire et dédoublonner.
//!
//! Il ne lit aucun fichier : il relit la base. C'est pourquoi il vit hors de la
//! porte `systeme-natif`, à côté du parseur, qui est pur lui aussi.

use serde::Serialize;
use serde_json::Value;

use crate::db::Db;
use crate::error::AppResult;

use super::connaissance::{parse_fichier_solo, BlocParse};

/// Un bloc d'une version passée, dans la forme que l'interface sait rendre.
#[derive(Debug, Clone, Serialize)]
pub struct NoeudVersion {
    pub type_code: String,
    pub cle: Option<String>,
    pub props: Value,
    pub corps: String,
    pub enfants: Vec<NoeudVersion>,
}

impl From<BlocParse> for NoeudVersion {
    fn from(b: BlocParse) -> Self {
        Self {
            type_code: b.type_code,
            cle: b.cle,
            props: b.props,
            corps: b.corps,
            enfants: b.enfants.into_iter().map(Into::into).collect(),
        }
    }
}

/// Une version d'un fichier : ce qu'il contenait à une synchronisation donnée.
#[derive(Debug, Clone, Serialize)]
pub struct VersionFichier {
    /// 1 pour la plus ancienne retrouvée. Stable tant que l'historique ne change pas.
    pub numero: u32,
    pub ingestion_id: i64,
    /// Date de la synchronisation qui a fait entrer cette version.
    pub recue_le: String,
    /// La plus récente : celle qu'affiche la connaissance actuelle.
    pub actuelle: bool,
    /// Le front-matter du fichier.
    pub props: Value,
    pub corps: String,
    pub enfants: Vec<NoeudVersion>,
    /// Le texte du fichier tel qu'il est entré : ce dont une modification part,
    /// pour ne pas écraser ce que le projet aurait changé (`meme_texte`).
    pub texte: String,
}

/// Deux textes égaux au sens d'un fichier `.solo/` : fins de ligne et espaces
/// de fin ignorés. Une modification ne s'écrit que si le fichier est encore
/// celui dont elle est partie.
pub fn meme_texte(a: &str, b: &str) -> bool {
    normaliser(a) == normaliser(b)
}

/// Les versions d'un fichier `.solo/` d'un projet, **la plus récente d'abord**.
///
/// `repere` est le chemin relatif à `.solo/`, tel que l'adaptateur fichier
/// l'enregistre (`fiche.md`, `stack/technologie.md`…). Un fichier jamais
/// synchronisé depuis la migration 0049, ni désigné par un élément avant elle,
/// n'a aucune version : la liste est vide, ce n'est pas une erreur.
pub async fn versions_fichier(
    db: &Db,
    projet_id: i64,
    repere: &str,
) -> AppResult<Vec<VersionFichier>> {
    // SECURITY: la charge d'un `secrets.md` est déjà remplacée par une mention
    // à l'ingestion (adaptateur fichier), donc aucune valeur ne pourrait sortir
    // d'ici. Le refus explicite évite qu'un jour un autre adaptateur, moins
    // prudent, ne transforme cette lecture en fuite.
    if repere.rsplit('/').next() == Some("secrets.md") {
        return Err(anyhow::anyhow!("les versions de secrets.md ne se relisent pas").into());
    }
    let lignes: Vec<(i64, String, Option<String>)> = sqlx::query_as(
        "SELECT id, recue_le, charge_brute FROM ingestion \
         WHERE projet_id = ? AND repere = ? AND statut = 'structure' \
         ORDER BY id",
    )
    .bind(projet_id)
    .bind(repere)
    .fetch_all(db)
    .await?;

    let distinctes = distinctes(
        lignes
            .into_iter()
            .map(|(id, le, charge)| (id, le, charge.unwrap_or_default())),
    );
    let total = distinctes.len();
    let mut versions: Vec<VersionFichier> = distinctes
        .into_iter()
        .enumerate()
        .map(|(i, (ingestion_id, recue_le, contenu))| {
            let (props, corps, enfants) = parse_fichier_solo(&contenu);
            VersionFichier {
                numero: (i + 1) as u32,
                ingestion_id,
                recue_le,
                actuelle: i + 1 == total,
                props,
                corps,
                enfants: enfants.into_iter().map(Into::into).collect(),
                texte: contenu,
            }
        })
        .collect();
    versions.reverse();
    Ok(versions)
}

/// Ne garde, dans l'ordre chronologique, que les ingestions dont le contenu
/// diffère de la précédente gardée. Les fins de ligne ne comptent pas : un
/// fichier réenregistré sous Windows n'est pas une nouvelle version.
fn distinctes(
    lignes: impl IntoIterator<Item = (i64, String, String)>,
) -> Vec<(i64, String, String)> {
    let mut gardees: Vec<(i64, String, String)> = Vec::new();
    for (id, le, contenu) in lignes {
        let meme = gardees
            .last()
            .is_some_and(|(_, _, avant)| normaliser(avant) == normaliser(&contenu));
        if !meme {
            gardees.push((id, le, contenu));
        }
    }
    gardees
}

fn normaliser(s: &str) -> String {
    s.replace("\r\n", "\n").trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(id: i64, contenu: &str) -> (i64, String, String) {
        (id, format!("2026-12-0{id}"), contenu.to_string())
    }

    #[test]
    fn une_synchro_sans_changement_ne_fait_pas_de_version() {
        let v = distinctes([l(1, "a"), l(2, "a"), l(3, "b"), l(4, "b"), l(5, "a")]);
        let ids: Vec<i64> = v.iter().map(|x| x.0).collect();
        assert_eq!(ids, [1, 3, 5], "revenir à un contenu passé est une nouvelle version");
    }

    #[test]
    fn les_fins_de_ligne_ne_font_pas_une_version() {
        let v = distinctes([l(1, "a\nb\n"), l(2, "a\r\nb\r\n")]);
        assert_eq!(v.len(), 1);
    }
}
