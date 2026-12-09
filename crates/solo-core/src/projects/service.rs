//! Logique du Context Engine appelée par le controller : CRUD des projets/tâches,
//! requêtes de contexte aux deux niveaux (projet et inter-projets), ingestion et
//! structuration de la connaissance. S'appuie sur le pool sqlx (`db`).

mod adaptateur_composite;
mod adaptateur_saisie;
mod adaptateur_tableur;
mod audit_db;
mod connaissance;
mod decision;
mod dossiers;
mod entree;
mod mentions;
mod notes;
mod acces;
mod relais;
mod build;
mod script;
mod versions;

// ── Derrière la frontière du cœur portable (`archi-coeur-portable`) ─────────
// Ces quatre modules lisent ou écrivent des **fichiers**. Ils vivent derrière la
// porte `systeme-natif` : sans elle, le cœur compile quand même — c'est la
// preuve que la logique n'en dépend pas.
#[cfg(feature = "systeme-natif")]
mod adaptateur_fichier;
#[cfg(feature = "systeme-natif")]
mod decouverte;
#[cfg(feature = "systeme-natif")]
mod depot;
#[cfg(feature = "systeme-natif")]
mod media;
#[cfg(feature = "systeme-natif")]
mod scaffold;

pub use audit_db::{auditer, AuditBd, ConnexionBd};
pub use dossiers::{
    ajouter_projet_dossier, creer_dossier, definir_dossiers_projet, lister_dossiers,
    renommer_dossier, retirer_projet_dossier, supprimer_dossier,
};
pub use connaissance::{ingerer_element, lister_connaissance, resoudre_relations};
// Le contrat d'entrée commun (`archi-adaptateur-contrat`) : toute source, quelle
// qu'elle soit, présente un `Lot` d'`Entrant` à `admettre`. Les adaptateurs sont
// des producteurs de lots, rien de plus.
pub use entree::{admettre, Admission, Entrant, Lien, Lot};
// Documents › Notes : la note en base, et la règle à trois voies avec son fichier.
pub use notes::{
    code_valide as code_note_valide, composer as composer_note, decomposer as decomposer_note,
    enregistrer as enregistrer_note, etat as etat_note, etat_sans_disque as etat_note_sans_disque,
    lister as lister_notes, obtenir as obtenir_note, recevoir as recevoir_note,
    apercu as apercu_connaissance, repere as repere_note, supprimer as supprimer_note, EtatNote,
    NoeudApercu, Note, DOSSIER_NOTES, TYPE_NOTE,
};
// `.solo/acces.md` : un accès de plus, composé ici, écrit par l'agent.
pub use acces::{ajouter as ajouter_acces, AccesNouveau};
// Le relais du tunnel : quelle application locale peut l'être, et son adresse.
pub use relais::{adresse_acces, cible_locale, CibleLocale};
// L'exécutable d'un accès livré en build : quel chemin peut l'être, et son nom.
pub use build::{build_acces, chemin_build, nom_telechargement, BuildAcces, EXTENSIONS_BUILD};
// Une séquence de `.solo/script/`, neuve ou allongée.
pub use script::{ajouter as ajouter_script, nom_script, CommandeNouvelle, ScriptNouveau};
// `[[code]]` : ce que chaque code désigne.
pub use mentions::{cibles as cibles_mentions, extraire as extraire_mentions, Cible};
// L'historique d'un fichier `.solo/`, relu dans les charges brutes des ingestions.
pub use versions::{meme_texte, versions_fichier, NoeudVersion, VersionFichier};
// L'entrée « fichier » est un adaptateur parmi d'autres, pas le modèle.
#[cfg(feature = "systeme-natif")]
pub use adaptateur_fichier::{ingerer_categorie, ingerer_fichier_chemin, ingerer_projet};
// Spécimen 1 du Socle : une source sans nom de fichier (`archi-source-saisie`).
pub use adaptateur_saisie::{saisir, Saisie};
// Spécimen 2 : une entrée, N éléments (`archi-source-tableur`).
// (`importer` est déjà pris par la découverte de projets : on nomme la source.)
pub use adaptateur_tableur::{
    importer as importer_tableur, lire as lire_tableur, Colonne, Import, Mapping, Rapport,
};
// Spécimen 3 : un lot cohésif dont les membres se référencent
// (`archi-entree-composite`).
pub use adaptateur_composite::{ingerer_composite, Composite, EntreeComposite, Membre};
#[cfg(feature = "systeme-natif")]
pub use decouverte::{importer, scanner, ImportProjet, ProjetDetecte};
#[cfg(feature = "systeme-natif")]
pub use scaffold::{
    comparer_gabarits_claude, comparer_gabarits_projet, generer_squelette,
    mettre_a_jour_gabarits_claude, mettre_a_jour_gabarits_projet, squelette_existe,
    EtatGabarit, EtatSquelette, FichierGabarit, InfosSquelette, NOTE_MISE_A_JOUR,
};
#[cfg(feature = "systeme-natif")]
pub use media::{
    ajouter_media, definir_icone_projet, lister_media, retirer_icone_projet, supprimer_media,
};

use crate::db::Db;
use crate::error::AppResult;

use std::collections::HashMap;

use super::model::{ModifProjet, NouveauProjet, Projet, ProjetAvecTags, Tag};

/// Colonnes du `Projet`, partagées par les requêtes (l'ordre doit suivre la struct).
const COLONNES_PROJET: &str = "id, uid, nom, chemin, type, etat, source_detection, \
                               description, derniere_activite_le, cree_le, maj_le, \
                               dossier_id";

/// Crée un projet enregistré manuellement et le renvoie tel que persisté.
/// (MySQL n'a pas de `RETURNING` portable → INSERT puis SELECT par id généré.)
pub async fn creer_projet(db: &Db, nouveau: &NouveauProjet) -> AppResult<Projet> {
    // Le projet reçoit son identité en entrant, comme tout élément
    // (cf. `archi-id-interne`). Le déclencheur de la base refuse une ligne sans.
    let res = sqlx::query(
        "INSERT INTO projet (nom, chemin, source_detection, type, description, uid) \
         VALUES (?, ?, 'manuel', ?, ?, ?)",
    )
    .bind(&nouveau.nom)
    .bind(&nouveau.chemin)
    .bind(&nouveau.type_projet)
    .bind(&nouveau.description)
    .bind(crate::identite::nouvel_uid())
    .execute(db)
    .await?;
    let id = res.last_insert_rowid();
    obtenir_projet(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("projet introuvable après création").into())
}

/// Liste tous les projets, les plus récents d'abord.
pub async fn lister_projets(db: &Db) -> AppResult<Vec<Projet>> {
    let sql = format!("SELECT {COLONNES_PROJET} FROM projet ORDER BY cree_le DESC, id DESC");
    let projets = sqlx::query_as::<_, Projet>(&sql).fetch_all(db).await?;
    Ok(projets)
}

/// Récupère un projet par son id, `None` s'il n'existe pas.
pub async fn obtenir_projet(db: &Db, id: i64) -> AppResult<Option<Projet>> {
    let sql = format!("SELECT {COLONNES_PROJET} FROM projet WHERE id = ?");
    let projet = sqlx::query_as::<_, Projet>(&sql)
        .bind(id)
        .fetch_optional(db)
        .await?;
    Ok(projet)
}

/// Met à jour les champs fournis d'un projet (les `None` sont laissés inchangés)
/// et renvoie le projet à jour. La contrainte CHECK du schéma valide `etat`.
pub async fn modifier_projet(db: &Db, id: i64, modif: &ModifProjet) -> AppResult<Projet> {
    sqlx::query(
        "UPDATE projet SET \
           nom = COALESCE(?, nom), \
           type = COALESCE(?, type), \
           description = COALESCE(?, description), \
           etat = COALESCE(?, etat), \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE id = ?",
    )
    .bind(&modif.nom)
    .bind(&modif.type_projet)
    .bind(&modif.description)
    .bind(&modif.etat)
    .bind(id)
    .execute(db)
    .await?;
    obtenir_projet(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("projet introuvable").into())
}

/// Supprime **définitivement** un projet de Solo : sa ligne, et en cascade sa
/// connaissance, ses ingestions, ses rangements. **Jamais son dossier sur le
/// disque** — Solo n'efface pas le travail de la personne.
///
/// Seulement depuis la corbeille (état `archive`) : un projet en cours ne
/// disparaît pas d'un geste, il passe d'abord par « Mettre à la corbeille ».
pub async fn supprimer_projet(db: &Db, id: i64) -> AppResult<()> {
    let fait = sqlx::query("DELETE FROM projet WHERE id = ? AND etat = 'archive'")
        .bind(id)
        .execute(db)
        .await?;
    if fait.rows_affected() == 0 {
        return Err(anyhow::anyhow!(
            "seul un projet de la corbeille se supprime définitivement —              mets-le d'abord à la corbeille"
        )
        .into());
    }
    Ok(())
}

/// Liste les projets enrichis de leurs tags et de leur icône (média `icone`).
pub async fn lister_projets_avec_tags(db: &Db) -> AppResult<Vec<ProjetAvecTags>> {
    let projets = lister_projets(db).await?;

    let liens: Vec<(i64, i64, String, Option<String>)> = sqlx::query_as(
        "SELECT pt.projet_id, t.id, t.libelle, t.categorie \
         FROM projet_tag pt JOIN tag t ON t.id = pt.tag_id \
         ORDER BY t.libelle",
    )
    .fetch_all(db)
    .await?;

    // Icône courante de chaque projet : le dernier média de collection `icone`
    // (jointure sur MAX(id) par projet — compatible ONLY_FULL_GROUP_BY).
    let icones: Vec<(i64, String)> = sqlx::query_as(
        "SELECT m.projet_id, m.contenu FROM media m \
         JOIN (SELECT projet_id, MAX(id) AS mid FROM media \
               WHERE projet_id IS NOT NULL AND collection = 'icone' \
               GROUP BY projet_id) latest ON m.id = latest.mid",
    )
    .fetch_all(db)
    .await?;
    let icone_par_projet: HashMap<i64, String> = icones.into_iter().collect();

    // Dossiers où chaque projet est rangé (relation N-N `projet_dossier`).
    let rangements: Vec<(i64, i64)> =
        sqlx::query_as("SELECT projet_id, dossier_id FROM projet_dossier")
            .fetch_all(db)
            .await?;

    let mut resultat: Vec<ProjetAvecTags> = projets
        .into_iter()
        .map(|projet| {
            let image = icone_par_projet.get(&projet.id).cloned();
            ProjetAvecTags {
                projet,
                image,
                tags: Vec::new(),
                dossier_ids: Vec::new(),
                modifie_le: String::new(),
                acces: Vec::new(),
                depot: None,
                appareils: Vec::new(),
            }
        })
        .collect();

    // Une ré-ingestion identique ne touche pas `maj_le` (S49) : la date d'un
    // élément dit donc une vraie modification.
    let connaissance: Vec<(i64, String)> = sqlx::query_as(
        "SELECT projet_id, MAX(maj_le) FROM element_connaissance          WHERE projet_id IS NOT NULL GROUP BY projet_id",
    )
    .fetch_all(db)
    .await?;
    let connaissance: HashMap<i64, String> = connaissance.into_iter().collect();
    for p in &mut resultat {
        let mut dates = vec![p.projet.maj_le.clone()];
        dates.extend(p.projet.derniere_activite_le.clone());
        dates.extend(connaissance.get(&p.projet.id).cloned());
        p.modifie_le = dates.into_iter().max().unwrap_or_default();
    }
    resultat.sort_by(|a, b| b.modifie_le.cmp(&a.modifie_le).then(b.projet.id.cmp(&a.projet.id)));

    let index: HashMap<i64, usize> = resultat
        .iter()
        .enumerate()
        .map(|(i, p)| (p.projet.id, i))
        .collect();

    for (projet_id, id, libelle, categorie) in liens {
        if let Some(&i) = index.get(&projet_id) {
            resultat[i].tags.push(Tag {
                id,
                libelle,
                categorie,
            });
        }
    }

    for (projet_id, dossier_id) in rangements {
        if let Some(&i) = index.get(&projet_id) {
            resultat[i].dossier_ids.push(dossier_id);
        }
    }

    // Où le projet existe hors de sa machine : ses accès déclarés, son dépôt
    // distant, les appareils qui l'ont ouvert. La liste en tire des icônes.
    let acces: Vec<(i64, String)> = sqlx::query_as(
        "SELECT DISTINCT e.projet_id, LOWER(TRIM(json_extract(e.valeur, '$.props.genre')))          FROM element_connaissance e JOIN type_connaissance t ON t.id = e.type_id          WHERE t.code = 'acces' AND json_valid(e.valeur)            AND TRIM(COALESCE(json_extract(e.valeur, '$.props.genre'), '')) <> ''          ORDER BY 2",
    )
    .fetch_all(db)
    .await?;
    for (projet_id, genre) in acces {
        if let Some(&i) = index.get(&projet_id) {
            resultat[i].acces.push(genre);
        }
    }
    for (projet_id, nom) in crate::appareil::appareils_par_projet(db).await? {
        if let Some(&i) = index.get(&projet_id) {
            resultat[i].appareils.push(nom);
        }
    }
    #[cfg(feature = "systeme-natif")]
    for p in &mut resultat {
        p.depot = depot::hote_du_projet(&p.projet.chemin);
    }

    Ok(resultat)
}

/// Assigne un tag (créé à la volée s'il n'existe pas) à un projet. Idempotent.
pub async fn assigner_tag(db: &Db, projet_id: i64, libelle: &str) -> AppResult<Tag> {
    let libelle = libelle.trim();
    sqlx::query("INSERT OR IGNORE INTO tag (libelle) VALUES (?)")
        .bind(libelle)
        .execute(db)
        .await?;
    let tag: Tag = sqlx::query_as("SELECT id, libelle, categorie FROM tag WHERE libelle = ?")
        .bind(libelle)
        .fetch_one(db)
        .await?;
    sqlx::query("INSERT OR IGNORE INTO projet_tag (projet_id, tag_id) VALUES (?, ?)")
        .bind(projet_id)
        .bind(tag.id)
        .execute(db)
        .await?;
    Ok(tag)
}

/// Retire un tag d'un projet (le tag lui-même reste en base).
pub async fn retirer_tag(db: &Db, projet_id: i64, tag_id: i64) -> AppResult<()> {
    sqlx::query("DELETE FROM projet_tag WHERE projet_id = ? AND tag_id = ?")
        .bind(projet_id)
        .bind(tag_id)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COMPTEUR: AtomicU64 = AtomicU64::new(0);

    async fn pool_test() -> Db {
        let _ = COMPTEUR.fetch_add(1, Ordering::Relaxed);
        crate::db::connect_test().await
    }

    #[tokio::test]
    async fn creer_puis_lister() {
        let db = pool_test().await;

        let nouveau = NouveauProjet {
            nom: "Mon projet".into(),
            chemin: "/tmp/mon-projet".into(),
            type_projet: Some("tauri".into()),
            description: None,
        };
        let cree = creer_projet(&db, &nouveau).await.unwrap();
        assert_eq!(cree.nom, "Mon projet");
        assert_eq!(cree.etat, "candidat"); // valeur par défaut du schéma
        assert_eq!(cree.source_detection, "manuel");
        assert_eq!(cree.type_projet.as_deref(), Some("tauri"));

        let projets = lister_projets(&db).await.unwrap();
        assert_eq!(projets.len(), 1);
        assert_eq!(projets[0].id, cree.id);

        db.close().await;
    }

    #[tokio::test]
    async fn obtenir_et_modifier() {
        let db = pool_test().await;
        let cree = creer_projet(
            &db,
            &NouveauProjet {
                nom: "Avant".into(),
                chemin: "/tmp/a".into(),
                type_projet: None,
                description: None,
            },
        )
        .await
        .unwrap();

        // obtenir existant / inexistant
        assert!(obtenir_projet(&db, cree.id).await.unwrap().is_some());
        assert!(obtenir_projet(&db, 99999).await.unwrap().is_none());

        // modifier nom + passage d'état, le reste inchangé
        let modif = ModifProjet {
            nom: Some("Après".into()),
            etat: Some("actif".into()),
            ..Default::default()
        };
        let maj = modifier_projet(&db, cree.id, &modif).await.unwrap();
        assert_eq!(maj.nom, "Après");
        assert_eq!(maj.etat, "actif");
        assert_eq!(maj.chemin, cree.chemin); // inchangé

        // un état hors CHECK est rejeté
        let invalide = ModifProjet {
            etat: Some("n_importe_quoi".into()),
            ..Default::default()
        };
        assert!(modifier_projet(&db, cree.id, &invalide).await.is_err());

        db.close().await;
    }

    #[tokio::test]
    async fn tags_assigner_lister_retirer() {
        let db = pool_test().await;
        let p = creer_projet(
            &db,
            &NouveauProjet {
                nom: "Jeu".into(),
                chemin: "/tmp/jeu".into(),
                type_projet: Some("godot".into()),
                description: None,
            },
        )
        .await
        .unwrap();

        // assignation idempotente
        let tag = assigner_tag(&db, p.id, "jeux").await.unwrap();
        let tag2 = assigner_tag(&db, p.id, "jeux").await.unwrap();
        assert_eq!(tag.id, tag2.id);

        let avec = lister_projets_avec_tags(&db).await.unwrap();
        assert_eq!(avec.len(), 1);
        assert_eq!(avec[0].tags.len(), 1);
        assert_eq!(avec[0].tags[0].libelle, "jeux");

        retirer_tag(&db, p.id, tag.id).await.unwrap();
        let apres = lister_projets_avec_tags(&db).await.unwrap();
        assert!(apres[0].tags.is_empty());

        db.close().await;
    }

    /// À côté du nom, où le projet existe hors de sa machine : ses accès
    /// déclarés, l'hôte de son dépôt distant (jamais l'adresse entière), les
    /// appareils qui l'ont ouvert — un appareil révoqué disparaît.
    #[cfg(feature = "systeme-natif")]
    #[tokio::test]
    async fn la_liste_dit_ou_le_projet_existe_ailleurs() {
        let db = pool_test().await;
        let dossier = std::env::temp_dir().join(format!("solo-presence-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(dossier.join(".solo")).unwrap();
        std::fs::create_dir_all(dossier.join(".git")).unwrap();
        std::fs::write(
            dossier.join(".git/config"),
            "[remote \"origin\"]
	url = https://moi:jeton@github.com/moi/x.git
",
        )
        .unwrap();
        std::fs::write(
            dossier.join(".solo/acces.md"),
            "---
titre: Accès
---

::: acces
---
code: site
nom: Site
genre: web
---
:::

             ::: acces
---
code: app
nom: App
genre: Android
---
:::

             ::: acces
---
code: site-recette
nom: Recette
genre: web
---
:::
",
        )
        .unwrap();
        let p = creer_projet(
            &db,
            &NouveauProjet {
                nom: "present".into(),
                chemin: dossier.to_string_lossy().into_owned(),
                type_projet: None,
                description: None,
            },
        )
        .await
        .unwrap();
        ingerer_projet(&db, p.id).await.unwrap();
        let tel = crate::appareil::jumeler(&db, "Pixel").await.unwrap();
        crate::appareil::noter_projet(&db, tel.appareil.id, p.id).await.unwrap();
        crate::appareil::noter_projet(&db, tel.appareil.id, p.id).await.unwrap();
        crate::appareil::noter_projet(&db, tel.appareil.id, 999_999).await.unwrap();

        let liste = lister_projets_avec_tags(&db).await.unwrap();
        assert_eq!(liste[0].acces, ["android", "web"], "distincts, triés, en minuscules");
        assert_eq!(liste[0].depot.as_deref(), Some("github.com"));
        assert_eq!(liste[0].appareils, ["Pixel"], "une ligne par couple, pas par visite");

        crate::appareil::revoquer(&db, tel.appareil.id).await.unwrap();
        assert!(lister_projets_avec_tags(&db).await.unwrap()[0].appareils.is_empty());

        let _ = std::fs::remove_dir_all(&dossier);
        db.close().await;
    }

    /// Supprimer définitivement ne vaut que depuis la corbeille, et emporte la
    /// connaissance du projet avec lui.
    #[tokio::test]
    async fn on_ne_supprime_definitivement_que_depuis_la_corbeille() {
        let db = pool_test().await;
        let p = creer_projet(
            &db,
            &NouveauProjet {
                nom: "jetable".into(),
                chemin: "/tmp/jetable".into(),
                type_projet: None,
                description: None,
            },
        )
        .await
        .unwrap();
        assert_ne!(p.etat, "archive");
        assert!(supprimer_projet(&db, p.id).await.is_err(), "un projet en cours reste");
        assert_eq!(lister_projets_avec_tags(&db).await.unwrap().len(), 1);

        let modif = ModifProjet { etat: Some("archive".into()), ..Default::default() };
        modifier_projet(&db, p.id, &modif).await.unwrap();
        supprimer_projet(&db, p.id).await.unwrap();
        assert!(lister_projets_avec_tags(&db).await.unwrap().is_empty());
        assert!(supprimer_projet(&db, p.id).await.is_err(), "rien à supprimer deux fois");
        db.close().await;
    }

    /// La liste se trie sur la dernière modification — celle de la
    /// connaissance comprise, que la ligne du projet ne voit pas.
    #[tokio::test]
    async fn liste_triee_par_derniere_modification() {
        let db = pool_test().await;
        let nouveau = |nom: &str| NouveauProjet {
            nom: nom.into(),
            chemin: format!("/tmp/{nom}"),
            type_projet: None,
            description: None,
        };
        let ancien = creer_projet(&db, &nouveau("ancien")).await.unwrap();
        let recent = creer_projet(&db, &nouveau("recent")).await.unwrap();
        sqlx::query("UPDATE projet SET maj_le = '2020-01-01T00:00:00.000Z', cree_le = '2020-01-01T00:00:00.000Z'")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("UPDATE projet SET maj_le = '2021-01-01T00:00:00.000Z' WHERE id = ?")
            .bind(recent.id)
            .execute(&db)
            .await
            .unwrap();
        let noms = |l: Vec<ProjetAvecTags>| l.into_iter().map(|p| p.projet.nom).collect::<Vec<_>>();
        assert_eq!(noms(lister_projets_avec_tags(&db).await.unwrap()), ["recent", "ancien"]);

        ingerer_element(
            &db,
            ancien.id,
            "note",
            Some("n1"),
            &serde_json::json!({ "props": {}, "corps": "touché" }),
            &crate::provenance::Provenance::saisie(),
        )
        .await
        .unwrap();
        let liste = lister_projets_avec_tags(&db).await.unwrap();
        assert!(liste[0].modifie_le > "2021".to_string(), "{}", liste[0].modifie_le);
        assert_eq!(noms(liste), ["ancien", "recent"]);
    }
}
