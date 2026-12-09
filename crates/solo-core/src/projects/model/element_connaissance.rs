//! Modèle `ElementConnaissance` — vue de lecture (avec le code de type joint).

use serde::Serialize;
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ElementConnaissance {
    pub id: i64,
    /// Identité opaque, attribuée à l'entrée et jamais modifiée. `id` n'est
    /// qu'un compteur local au magasin ; c'est `uid` qui voyage.
    pub uid: String,
    pub parent_id: Option<i64>,
    /// Code du type (`type_connaissance.code`) → pilote le rendu côté UI.
    pub type_code: String,
    pub cle: Option<String>,
    /// JSON `{ props, corps }`.
    pub valeur: String,
    pub ordre: Option<i64>,
    /// Canal par lequel l'élément est entré (`fichier`, `saisie`, …).
    /// Attribut **ordinaire** : il peut changer, contrairement à `uid`.
    pub source: String,
    /// Repère opaque, propre à la source. `None` est un cas normal — une saisie
    /// n'a rien à repérer. Le cœur ne l'interprète jamais.
    pub repere_origine: Option<String>,
    /// Date de **première** entrée (une ré-ingestion ne la touche pas).
    pub entre_le: String,
}
