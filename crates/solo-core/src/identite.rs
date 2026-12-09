//! L'identifiant interne — tâche d'idéation `archi-id-interne`.
//!
//! « Attribuer à chaque élément, au moment où il entre, un identifiant qui lui
//! est propre — opaque, immuable, jamais dérivé de son emplacement ni
//! réattribué. C'est la brique dont dépend tout le reste de l'idéation. »
//!
//! **Pourquoi la clé primaire ne suffit pas.** `id` est un compteur local au
//! magasin : le même élément aurait un numéro différent dans SQLite, dans
//! PostgreSQL et dans le navigateur, et deux éléments distincts porteraient le
//! même. Or le modèle repose sur *même donnée, même résultat* à travers quatre
//! magasins. Il faut donc un identifiant qui ne dépende d'aucun compteur.
//!
//! **Pourquoi pas d'horodatage.** Un identifiant trié dans le temps (ULID,
//! UUIDv7) serait pratique, mais le cœur n'a **pas d'horloge** — c'est un accès
//! système, interdit ici. On s'en tient donc à 128 bits d'aléa : la probabilité
//! de collision reste négligeable très au-delà de ce que Solo produira jamais.
//!
//! **Ce que l'identifiant ne doit pas être** : ni un chemin de fichier, ni une
//! clé métier, ni quoi que ce soit qu'on puisse recalculer depuis le contenu.
//! S'il était dérivable, déplacer un fichier changerait l'identité de ce qu'il
//! contient — exactement le défaut que cette tâche corrige.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use rand::rngs::OsRng;
use rand::RngCore;

/// Longueur d'un identifiant interne : 16 octets en base64url = 22 caractères.
pub const LONGUEUR_UID: usize = 22;

/// Fabrique un identifiant interne. Aucun argument : rien de ce qui entoure
/// l'élément ne doit pouvoir influencer son identité.
pub fn nouvel_uid() -> String {
    let mut octets = [0u8; 16];
    OsRng.fill_bytes(&mut octets);
    B64.encode(octets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn deux_identifiants_ne_se_ressemblent_jamais() {
        let mut vus = HashSet::new();
        for _ in 0..10_000 {
            assert!(vus.insert(nouvel_uid()), "collision d'identifiant");
        }
    }

    #[test]
    fn la_forme_est_stable_et_utilisable_en_url() {
        let uid = nouvel_uid();
        assert_eq!(uid.len(), LONGUEUR_UID);
        assert!(
            uid.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
            "un identifiant doit traverser une URL sans encodage : {uid}"
        );
    }
}
