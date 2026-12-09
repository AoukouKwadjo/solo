//! Ne garder que ce qui sert — tâche d'idéation `archi-extraction-utile`.
//!
//! « Proposer, après analyse, de ne garder d'un lot que ce qui sert. Le contexte
//! ne transportant pas de binaire, l'analyse passe par une **instruction
//! fabriquée que la personne porte elle-même**. **L'action est proposée**, et
//! **l'original est conservé jusqu'à validation** : sous un modèle sans
//! historique d'asset, remplacer sans garde-fou transformerait un gain de place
//! en perte définitive. »
//!
//! ## Solo ne regarde pas les images, et c'est structurel
//!
//! La connaissance ne contient pas les octets (S50) — donc rien ici ne *sait*
//! quelle maquette sert. L'analyse est déléguée à ce qui sait lire une image, et
//! Solo fait ce qu'il fait déjà pour les impasses (S22) : il **assemble une
//! instruction** que la personne porte elle-même, avec le format de retour
//! dedans. C'est le même mécanisme, appliqué à un autre manque.
//!
//! Conséquence : le module ne contient **aucune heuristique**. Ni « les fichiers
//! de plus de trois mois », ni « les doublons de nom ». Un test refuse ce
//! vocabulaire, parce que la première heuristique écrite serait celle qui
//! supprime la bonne maquette.
//!
//! ## Trois temps, et le troisième ne vient jamais tout seul
//!
//! 1. [`instruction`] — ce qu'on va demander à l'extérieur ;
//! 2. [`proposer`] — ce qu'on garderait, ce qu'on écarterait. **Rien n'a
//!    bougé** : les fichiers sont tous encore là ;
//! 3. [`valider`] — et **seulement là**, ce qui est écarté peut partir.
//!
//! Le garde-fou est le troisième temps. Un asset n'a qu'un seul état (S50), il
//! n'y a pas d'historique, donc rien ne rattrape un retrait fait trop tôt.

use serde::Serialize;
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

pub const PROPOSEE: &str = "proposee";
pub const VALIDEE: &str = "validee";
pub const REFUSEE: &str = "refusee";

/// Une proposition d'élagage, telle qu'elle est conservée.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct Elagage {
    pub id: i64,
    pub uid: String,
    pub projet_id: i64,
    pub instruction: String,
    pub retenus: String,
    pub ecartes: String,
    pub statut: String,
    /// Ce que la validation a **réellement** retiré. Vide tant qu'elle n'a pas
    /// eu lieu — et c'est la différence entre proposer et faire.
    pub retires: String,
    pub cree_le: String,
}

fn liste(champ: &str) -> Vec<String> {
    champ
        .split('|')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

impl Elagage {
    pub fn retenus(&self) -> Vec<String> {
        liste(&self.retenus)
    }
    pub fn ecartes(&self) -> Vec<String> {
        liste(&self.ecartes)
    }
    pub fn retires(&self) -> Vec<String> {
        liste(&self.retires)
    }
    pub fn validee(&self) -> bool {
        self.statut == VALIDEE
    }
}

/// **L'instruction fabriquée**, que la personne porte elle-même.
///
/// Même forme que `prompt::fabriquer` (S22) : le contexte connu, ce qu'on
/// demande, et **le format de retour dedans** — c'est lui qui rend la réponse
/// rangeable sans rien comprendre.
///
/// Ce qu'elle donne à lire est ce que Solo sait : nom, type, taille. Pas les
/// octets, qui ne franchissent jamais cette frontière.
pub async fn instruction(db: &Db, projet_id: i64) -> AppResult<String> {
    let (nom, chemin): (String, String) =
        sqlx::query_as("SELECT nom, chemin FROM projet WHERE id = ?")
            .bind(projet_id)
            .fetch_one(db)
            .await?;
    let assets = crate::asset::lister(db, projet_id).await?;

    let mut texte = String::new();
    texte.push_str(&format!("Projet : {nom}\nEmplacement : {chemin}\n"));
    texte.push_str(
        "Objectif : dire lesquels de ces fichiers confiés servent encore au projet.\n\n\
         Les fichiers eux-mêmes ne sont pas joints : Solo n'en garde que la description \
         (règle « par référence, jamais par copie »). Ouvre-les depuis l'emplacement \
         ci-dessus si tu en as besoin.\n\n",
    );
    texte.push_str("Fichiers confiés :\n");
    if assets.is_empty() {
        texte.push_str("- (aucun)\n");
    } else {
        for a in &assets {
            texte.push_str(&format!(
                "- {} ({}, {} octets) — {}\n",
                a.nom, a.type_mime, a.taille, a.chemin
            ));
        }
    }
    texte.push_str(
        "\nRéponds en une ligne par fichier à **garder**, exactement au format :\n\
         garder = <nom du fichier>\n\
         Sans commentaire ni ponctuation autour. Dans le doute, garde : ce qui n'est pas \
         nommé sera proposé au retrait, et un asset n'a pas d'historique.\n",
    );
    Ok(texte)
}

/// Relit une réponse à l'instruction : les lignes `garder = <nom>`.
///
/// Tout ce qui n'est pas reconnu est **ignoré** — et le silence est du bon côté :
/// une ligne mal lue ne fait pas écarter un fichier, elle le laisse dans le
/// doute, donc dans les retenus.
pub fn lire_reponse(reponse: &str) -> Vec<String> {
    reponse
        .lines()
        .filter_map(|l| l.split_once('='))
        .filter(|(cle, _)| cle.trim().eq_ignore_ascii_case("garder"))
        .map(|(_, valeur)| valeur.trim().to_string())
        .filter(|v| !v.is_empty())
        .collect()
}

/// **Propose** de ne garder que ce qui est nommé. Rien n'est retiré.
///
/// Un fichier confié qui n'est pas nommé va dans `ecartes` — mais il est
/// **toujours là**, et il y restera tant que personne n'aura validé.
pub async fn proposer(
    db: &Db,
    projet_id: i64,
    instruction_portee: &str,
    a_garder: &[String],
) -> AppResult<Elagage> {
    let assets = crate::asset::lister(db, projet_id).await?;
    let garde = |a: &crate::asset::Asset| {
        a_garder
            .iter()
            .any(|g| g.trim() == a.nom || g.trim() == a.chemin)
    };
    let retenus: Vec<String> = assets.iter().filter(|a| garde(a)).map(|a| a.chemin.clone()).collect();
    let ecartes: Vec<String> = assets
        .iter()
        .filter(|a| !garde(a))
        .map(|a| a.chemin.clone())
        .collect();

    let res = sqlx::query(
        "INSERT INTO elagage (uid, projet_id, instruction, retenus, ecartes) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(projet_id)
    .bind(instruction_portee)
    .bind(retenus.join("|"))
    .bind(ecartes.join("|"))
    .execute(db)
    .await?;
    obtenir(db, res.last_insert_rowid())
        .await?
        .ok_or_else(|| anyhow::anyhow!("proposition introuvable après écriture").into())
}

/// Une proposition par son identifiant local.
pub async fn obtenir(db: &Db, id: i64) -> AppResult<Option<Elagage>> {
    let e = sqlx::query_as::<_, Elagage>(
        "SELECT id, uid, projet_id, instruction, retenus, ecartes, statut, retires, cree_le \
         FROM elagage WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(e)
}

/// Les propositions d'un projet, la plus récente d'abord.
pub async fn lister(db: &Db, projet_id: i64) -> AppResult<Vec<Elagage>> {
    let lignes = sqlx::query_as::<_, Elagage>(
        "SELECT id, uid, projet_id, instruction, retenus, ecartes, statut, retires, cree_le \
         FROM elagage WHERE projet_id = ? ORDER BY id DESC",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// **Valide une proposition** : c'est le seul moment où un fichier peut partir.
///
/// Rend la liste des emplacements à retirer **du disque** — le cœur ne touche
/// rien (S37), c'est l'agent qui efface, et seulement ce que cette liste nomme.
///
/// Refuser est une issue à part entière : la proposition est close, rien n'est
/// retiré, et elle reste consultable. Ne rien décider laisse tout en place.
pub async fn valider(db: &Db, id: i64, garder_tout: bool) -> AppResult<Elagage> {
    let e = obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("proposition d'élagage inconnue : {id}"))?;
    if e.statut != PROPOSEE {
        return Err(anyhow::anyhow!(
            "cette proposition est déjà « {} » : la rejouer retirerait des fichiers sur \
             une décision qui date.",
            e.statut
        )
        .into());
    }
    if garder_tout {
        sqlx::query(
            "UPDATE elagage SET statut = ?, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
             WHERE id = ?",
        )
        .bind(REFUSEE)
        .bind(id)
        .execute(db)
        .await?;
        return obtenir(db, id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("proposition introuvable").into());
    }

    // La référence part de la base ; les octets, eux, sont l'affaire de l'agent.
    let ecartes = e.ecartes();
    for chemin in &ecartes {
        sqlx::query("DELETE FROM asset WHERE projet_id = ? AND chemin = ?")
            .bind(e.projet_id)
            .bind(chemin)
            .execute(db)
            .await?;
    }
    sqlx::query(
        "UPDATE elagage SET statut = ?, retires = ?, \
         maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?",
    )
    .bind(VALIDEE)
    .bind(ecartes.join("|"))
    .bind(id)
    .execute(db)
    .await?;
    obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("proposition introuvable après validation").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_reponse_se_lit_ligne_par_ligne() {
        let lu = lire_reponse(
            "garder = accueil.png\n\
             garder=detail.png\n\
             je pense que les autres ne servent plus\n\
             GARDER = logo.svg\n",
        );
        assert_eq!(lu, vec!["accueil.png", "detail.png", "logo.svg"]);
    }

    #[test]
    fn une_reponse_illisible_ne_fait_rien_garder_de_moins() {
        // Le silence est du bon côté : rien n'est reconnu, donc rien n'est
        // nommé — et c'est à `proposer` de dire ce que ça implique, sous les
        // yeux de quelqu'un.
        assert!(lire_reponse("ça dépend de ce que tu veux faire").is_empty());
        assert!(lire_reponse("garder = ").is_empty());
    }
}
