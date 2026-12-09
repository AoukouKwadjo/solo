//! Modèle `Tag` + projection `ProjetAvecTags` (.claude/design/data-model.md).

use serde::Serialize;
use sqlx::FromRow;

use super::projet::Projet;

/// Un tag (catégorie) tel que stocké en base.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Tag {
    pub id: i64,
    pub libelle: String,
    pub categorie: Option<String>,
}

/// Un projet enrichi de ses tags, de son icône et des dossiers où il est rangé —
/// alimente le pager côté UI. `image` = data URL du média `icone` courant
/// (`None` → repli glyphe). `dossier_ids` = tous les dossiers contenant ce projet
/// (relation N-N `projet_dossier` ; vide = posé à la racine du bureau).
#[derive(Debug, Clone, Serialize)]
pub struct ProjetAvecTags {
    #[serde(flatten)]
    pub projet: Projet,
    pub image: Option<String>,
    pub tags: Vec<Tag>,
    pub dossier_ids: Vec<i64>,
    /// La dernière fois que le projet a changé : sa ligne, sa connaissance ou son
    /// activité, la plus récente des trois. La liste se trie dessus.
    pub modifie_le: String,
    /// Les genres d'accès déclarés dans `.solo/acces.md` (`web`, `android`…),
    /// distincts, triés.
    pub acces: Vec<String>,
    /// L'hôte du dépôt distant (`github.com`), lu dans `.git/config` — jamais
    /// l'adresse entière, qui peut porter un identifiant.
    pub depot: Option<String>,
    /// Les appareils jumelés, non révoqués, qui ont ouvert ce projet.
    pub appareils: Vec<String>,
}
