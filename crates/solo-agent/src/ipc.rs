//! Le dispatcher : « une commande nommée + des arguments JSON » → un appel de
//! service du cœur.
//!
//! C'est le **contrat unique** de l'idéation (`archi-transport`) : la fenêtre,
//! le navigateur et demain un client léger envoient tous la même chose, seul le
//! transport change. On garde volontairement les noms de commandes de l'IPC
//! Tauri historique — le front n'a donc rien à réapprendre, et les deux
//! transports restent interchangeables.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use solo_core::db::Db;
use solo_core::error::AppResult;
use solo_core::projects::model::{ModifProjet, NouveauDossier, NouveauProjet};
use solo_core::projects::service as projets;
use solo_core::vault::sceau;
use solo_core::vault::service as coffre;

use crate::capacites::Capacites;
use crate::runner::service as runner;

/// `projetId` → `projet_id`. Tauri faisait cette conversion pour nous sur les
/// arguments de commande ; en HTTP, c'est à nous. On ne touche qu'au premier
/// niveau : les champs des structs imbriquées sont déjà nommés par serde.
fn en_snake(cle: &str) -> String {
    let mut sortie = String::with_capacity(cle.len() + 4);
    for c in cle.chars() {
        if c.is_ascii_uppercase() {
            sortie.push('_');
            sortie.push(c.to_ascii_lowercase());
        } else {
            sortie.push(c);
        }
    }
    sortie
}

fn normaliser(bruts: Value) -> Value {
    match bruts {
        Value::Object(objet) => {
            let mut normalise = Map::with_capacity(objet.len());
            for (cle, valeur) in objet {
                normalise.insert(en_snake(&cle), valeur);
            }
            Value::Object(normalise)
        }
        autre => autre,
    }
}

fn args<T: DeserializeOwned>(valeur: Value) -> AppResult<T> {
    serde_json::from_value(valeur)
        .map_err(|e| anyhow::anyhow!("arguments invalides : {e}").into())
}

fn ok<T: Serialize>(valeur: T) -> AppResult<Value> {
    serde_json::to_value(valeur).map_err(|e| anyhow::Error::from(e).into())
}

#[derive(Deserialize)]
struct Id {
    id: i64,
}
#[derive(Deserialize)]
struct ProjetId {
    projet_id: i64,
}
/// Ce qu'il faut pour résoudre un écran : le projet, le moment, et ce que le
/// client sait rendre.
///
/// Les capacités viennent du **client** et non de l'agent : ce sont celles du
/// rendu — `graphe`, `svg`, `large` — et l'agent ne peut pas les deviner. C'est
/// le même partage que `archi-capacites`, un cran plus loin.
#[derive(Deserialize)]
struct EcranProjet {
    projet_id: i64,
    #[serde(default)]
    moment: Option<String>,
    #[serde(default)]
    capacites: Vec<String>,
}

#[derive(Deserialize)]
struct ProjetChemin {
    projet_id: i64,
    chemin: String,
}
#[derive(Deserialize)]
struct IdNom {
    id: i64,
    nom: String,
}
#[derive(Deserialize)]
struct Chemin {
    chemin: String,
}
#[derive(Deserialize)]
struct ProjetDossier {
    projet_id: i64,
    dossier_id: i64,
}
#[derive(Deserialize)]
struct ProjetCle {
    projet_id: i64,
    cle: String,
}
#[derive(Deserialize)]
struct CommandeCwd {
    commande: String,
    cwd: Option<String>,
}

/// Refuse une commande que ce déploiement n'a pas le droit de servir.
///
// SECURITY: c'est ici que l'annonce de `capacites.rs` devient contraignante.
// Sans ce garde-fou, un agent en ligne annoncerait « je n'exécute rien » tout en
// exécutant : la déclaration serait décorative, donc pire qu'absente.
fn exige(capacite: bool, quoi: &str) -> AppResult<()> {
    if capacite {
        Ok(())
    } else {
        Err(anyhow::anyhow!("capacité indisponible sur ce déploiement : {quoi}").into())
    }
}

#[derive(Deserialize)]
struct ProjetCode {
    projet_id: i64,
    code: String,
}

async fn chemin_projet(db: &Db, projet_id: i64) -> AppResult<String> {
    Ok(projets::obtenir_projet(db, projet_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("projet introuvable : {projet_id}"))?
        .chemin)
}

/// `.solo/notes/<code>.md` du projet. Le code est vérifié avant de devenir un
/// chemin : un `../` ne doit mener nulle part ailleurs.
fn fichier_note(chemin: &str, code: &str) -> AppResult<std::path::PathBuf> {
    if !projets::code_note_valide(code) {
        return Err(anyhow::anyhow!("code de note invalide : « {code} »").into());
    }
    Ok(std::path::Path::new(chemin)
        .join(".solo")
        .join(projets::DOSSIER_NOTES)
        .join(format!("{code}.md")))
}

fn ecrire_note(fichier: &std::path::Path, texte: &str) -> AppResult<()> {
    if let Some(dossier) = fichier.parent() {
        std::fs::create_dir_all(dossier).map_err(anyhow::Error::from)?;
    }
    std::fs::write(fichier, texte).map_err(anyhow::Error::from)?;
    Ok(())
}

/// Une note, et où elle en est avec son fichier. `chemin` : le projet, quand
/// l'appelant a le droit de lire le disque — sinon Solo ne dit que ce qu'il a
/// envoyé.
#[derive(Serialize)]
struct VueNote {
    #[serde(flatten)]
    note: projets::Note,
    etat: projets::EtatNote,
}

fn vue_note(note: projets::Note, chemin: Option<&str>) -> VueNote {
    let etat = match chemin.and_then(|c| fichier_note(c, &note.code).ok()) {
        Some(f) => {
            let disque = std::fs::read_to_string(&f).ok();
            projets::etat_note(Some(&note.texte), note.synchronise.as_deref(), disque.as_deref())
        }
        None => projets::etat_note_sans_disque(Some(&note.texte), note.synchronise.as_deref()),
    };
    VueNote { note, etat }
}

/// Ce qu'une synchronisation a fait, note par note.
#[derive(Serialize, Default)]
struct RapportNotes {
    envoyees: Vec<String>,
    recues: Vec<String>,
    conflits: Vec<String>,
    a_jour: u32,
}

/// La synchronisation à trois voies (`solo_core::…::notes::etat`) : chaque note
/// part, revient, ou attend qu'on tranche. Les fichiers du dossier que Solo ne
/// connaît pas encore (écrits par l'IA du projet) entrent.
async fn synchroniser_notes(db: &Db, projet_id: i64) -> AppResult<RapportNotes> {
    let chemin = chemin_projet(db, projet_id).await?;
    let dossier = std::path::Path::new(&chemin).join(".solo").join(projets::DOSSIER_NOTES);
    let mut rapport = RapportNotes::default();
    let notes = projets::lister_notes(db, projet_id).await?;

    for n in &notes {
        let fichier = fichier_note(&chemin, &n.code)?;
        let disque = std::fs::read_to_string(&fichier).ok();
        match projets::etat_note(Some(&n.texte), n.synchronise.as_deref(), disque.as_deref()) {
            projets::EtatNote::AJour => {
                // Égaux sans avoir été consignés comme partagés : on le consigne,
                // sinon la prochaine divergence passerait pour un conflit.
                if n.synchronise.is_none() {
                    projets::recevoir_note(db, projet_id, &n.code, &n.texte).await?;
                }
                rapport.a_jour += 1;
            }
            projets::EtatNote::AEnvoyer => {
                ecrire_note(&fichier, &n.texte)?;
                projets::recevoir_note(db, projet_id, &n.code, &n.texte).await?;
                rapport.envoyees.push(n.code.clone());
            }
            projets::EtatNote::ARecevoir => {
                if let Some(texte) = &disque {
                    projets::recevoir_note(db, projet_id, &n.code, texte).await?;
                    rapport.recues.push(n.code.clone());
                }
            }
            projets::EtatNote::Conflit => rapport.conflits.push(n.code.clone()),
            projets::EtatNote::Envoyee => {}
        }
    }

    // Les fichiers nouveaux : écrits dans le projet, inconnus de Solo.
    if let Ok(entrees) = std::fs::read_dir(&dossier) {
        let mut nouveaux: Vec<(String, std::path::PathBuf)> = entrees
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .filter_map(|p| {
                let code = p.file_stem()?.to_string_lossy().to_string();
                Some((code, p))
            })
            .filter(|(code, _)| !notes.iter().any(|n| &n.code == code))
            .collect();
        nouveaux.sort();
        for (code, p) in nouveaux {
            // Un nom que Solo ne saurait pas réécrire reste où il est : on ne
            // renomme pas un fichier du projet dans son dos.
            if !projets::code_note_valide(&code) {
                continue;
            }
            let texte = std::fs::read_to_string(&p).map_err(anyhow::Error::from)?;
            projets::recevoir_note(db, projet_id, &code, &texte).await?;
            rapport.recues.push(code);
        }
    }
    Ok(rapport)
}

/// Exécute une commande du contrat. `commande` est le nom historique de l'IPC
/// Tauri, `bruts` l'objet d'arguments tel qu'envoyé par le client.
pub async fn appeler(
    db: &Db,
    capacites: &Capacites,
    commande: &str,
    bruts: Value,
) -> AppResult<Value> {
    let a = normaliser(bruts);

    // SECURITY: un agent en ligne ne jumelle aucun appareil et ne décide
    // d'aucun geste : il n'a ni machine derrière lui, ni personne devant elle
    // pour confirmer.
    if capacites.deploiement == crate::capacites::Deploiement::EnLigne
        && RESERVEES_MACHINE.contains(&commande)
    {
        return Err(anyhow::anyhow!("« {commande} » est réservé à l'agent d'une machine").into());
    }

    match commande {
        // ---- Context Engine : projets ------------------------------------
        "lister_projets" => ok(projets::lister_projets(db).await?),
        "lister_projets_avec_tags" => ok(projets::lister_projets_avec_tags(db).await?),
        "obtenir_projet" => {
            let a: Id = args(a)?;
            ok(projets::obtenir_projet(db, a.id).await?)
        }
        "creer_projet" => {
            #[derive(Deserialize)]
            struct A {
                nouveau: NouveauProjet,
            }
            let a: A = args(a)?;
            ok(projets::creer_projet(db, &a.nouveau).await?)
        }
        "modifier_projet" => {
            #[derive(Deserialize)]
            struct A {
                id: i64,
                modif: ModifProjet,
            }
            let a: A = args(a)?;
            ok(projets::modifier_projet(db, a.id, &a.modif).await?)
        }
        "supprimer_projet" => {
            // SECURITY: irréversible (`security.md` §6). La base seule est
            // touchée — jamais le dossier du projet — mais on l'exige comme un
            // geste de la machine : depuis un appareil, il est **proposé**
            // (`commande_en_attente`) et ne part qu'après confirmation ici. Un
            // téléphone volé ne vide pas Solo.
            exige(capacites.disque, "supprimer définitivement un projet")?;
            let a: Id = args(a)?;
            ok(projets::supprimer_projet(db, a.id).await?)
        }

        // ---- Tags ---------------------------------------------------------
        "assigner_tag" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                libelle: String,
            }
            let a: A = args(a)?;
            ok(projets::assigner_tag(db, a.projet_id, &a.libelle).await?)
        }
        "retirer_tag" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                tag_id: i64,
            }
            let a: A = args(a)?;
            ok(projets::retirer_tag(db, a.projet_id, a.tag_id).await?)
        }

        // ---- Dossiers du bureau -------------------------------------------
        "lister_dossiers" => ok(projets::lister_dossiers(db).await?),
        "creer_dossier_projet" => {
            #[derive(Deserialize)]
            struct A {
                nouveau: NouveauDossier,
            }
            let a: A = args(a)?;
            ok(projets::creer_dossier(db, &a.nouveau.nom, a.nouveau.parent_id).await?)
        }
        "renommer_dossier" => {
            let a: IdNom = args(a)?;
            ok(projets::renommer_dossier(db, a.id, &a.nom).await?)
        }
        "supprimer_dossier" => {
            let a: Id = args(a)?;
            ok(projets::supprimer_dossier(db, a.id).await?)
        }
        "ajouter_projet_dossier" => {
            let a: ProjetDossier = args(a)?;
            ok(projets::ajouter_projet_dossier(db, a.projet_id, a.dossier_id).await?)
        }
        "retirer_projet_dossier" => {
            let a: ProjetDossier = args(a)?;
            ok(projets::retirer_projet_dossier(db, a.projet_id, a.dossier_id).await?)
        }
        "definir_dossiers_projet" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                dossier_ids: Vec<i64>,
            }
            let a: A = args(a)?;
            ok(projets::definir_dossiers_projet(db, a.projet_id, &a.dossier_ids).await?)
        }

        // ---- Médias --------------------------------------------------------
        "definir_icone_projet" => {
            let a: ProjetChemin = args(a)?;
            ok(projets::definir_icone_projet(db, a.projet_id, &a.chemin).await?)
        }
        "retirer_icone_projet" => {
            let a: ProjetId = args(a)?;
            ok(projets::retirer_icone_projet(db, a.projet_id).await?)
        }
        "ajouter_media" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: Option<i64>,
                collection: String,
                chemin: String,
            }
            let a: A = args(a)?;
            ok(projets::ajouter_media(db, a.projet_id, &a.collection, &a.chemin).await?)
        }
        "lister_media" => {
            let a: ProjetId = args(a)?;
            ok(projets::lister_media(db, a.projet_id).await?)
        }
        "supprimer_media" => {
            let a: Id = args(a)?;
            ok(projets::supprimer_media(db, a.id).await?)
        }

        // ---- Connaissance ---------------------------------------------------
        "lister_connaissance" => {
            let a: ProjetId = args(a)?;
            ok(projets::lister_connaissance(db, a.projet_id).await?)
        }
        // Les personas du projet : ingérés d'abord, puis les rapports trouvés
        // sur le disque (`reports/*persona*.md`…) qui ne l'ont jamais été.
        // Sans `disque`, seuls les premiers — rien n'échoue, rien n'est caché.
        "personas_projet" => {
            let a: ProjetId = args(a)?;
            ok(crate::personas::corpus_projet(db, a.projet_id, capacites.disque).await?)
        }
        "ingerer_connaissance" => {
            let a: ProjetChemin = args(a)?;
            ok(projets::ingerer_fichier_chemin(db, a.projet_id, &a.chemin).await?)
        }
        "ingerer_projet_connaissance" => {
            let a: ProjetId = args(a)?;
            ok(projets::ingerer_projet(db, a.projet_id).await?)
        }
        // Faire entrer un élément sans fichier : une saisie, un import, une
        // source qui n'a pas d'emplacement (cf. `archi-id-provenance`).
        "ingerer_element" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                type_code: String,
                cle: Option<String>,
                valeur: Value,
                #[serde(default)]
                source: Option<String>,
                #[serde(default)]
                repere: Option<String>,
            }
            let a: A = args(a)?;
            let provenance = match a.source {
                Some(s) => solo_core::provenance::Provenance::depuis(s, a.repere),
                None => solo_core::provenance::Provenance::saisie(),
            };
            ok(projets::ingerer_element(
                db,
                a.projet_id,
                &a.type_code,
                a.cle.as_deref(),
                &a.valeur,
                &provenance,
            )
            .await?)
        }
        // Spécimen 1 du Socle (`archi-source-saisie`) : on écrit un texte, il
        // devient un élément. Aucun fichier, aucun chemin, aucune autorisation
        // particulière — c'est ce dépouillement qui éprouve le contrat d'entrée.
        "saisir_connaissance" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                #[serde(flatten)]
                saisie: projets::Saisie,
            }
            let a: A = args(a)?;
            ok(projets::saisir(db, a.projet_id, &a.saisie).await?)
        }
        // Spécimen 2 (`archi-source-tableur`) : **une** entrée, N éléments. Le
        // mapping est déclaré par l'appelant — rien n'est deviné, et ce qui
        // n'entre pas (colonne non réclamée) laisse une trace.
        "importer_tableur" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                contenu: String,
                mapping: projets::Mapping,
            }
            let a: A = args(a)?;
            ok(projets::importer_tableur(db, a.projet_id, &a.contenu, &a.mapping).await?)
        }
        // Spécimen 3 (`archi-entree-composite`) : un ensemble cohésif entre en
        // une fois, ses membres se référencent, et le lot compte pour **une**
        // entrée. Les noms de membres sont préfixés par le lot — c'est là tout
        // l'espace de noms.
        "ingerer_composite" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                lot: projets::Composite,
            }
            let a: A = args(a)?;
            ok(projets::ingerer_composite(db, a.projet_id, &a.lot).await?)
        }
        "ingerer_categorie_connaissance" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                categorie: String,
            }
            let a: A = args(a)?;
            ok(projets::ingerer_categorie(db, a.projet_id, &a.categorie).await?)
        }
        // Les versions de la fiche projet : chaque synchronisation qui a changé
        // `.solo/fiche.md`. Le repère est fixé ici plutôt que reçu : la commande
        // ne sert qu'à la fiche, et ne peut pas devenir une lecture de n'importe
        // quelle charge brute.
        "versions_fiche" => {
            let a: ProjetId = args(a)?;
            ok(projets::versions_fichier(db, a.projet_id, "fiche.md").await?)
        }
        // La fiche modifiée dans Solo : réécrite **si** le fichier est encore
        // celui dont la modification est partie (`base`), sinon refusée — ce
        // que le projet (ou Claude) y a changé entre-temps ne s'écrase pas.
        "ecrire_fiche" => {
            exige(capacites.disque, "écrire .solo/fiche.md")?;
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                texte: String,
                base: String,
            }
            let a: A = args(a)?;
            let chemin = chemin_projet(db, a.projet_id).await?;
            let fichier = std::path::Path::new(&chemin).join(".solo").join("fiche.md");
            let actuel = std::fs::read_to_string(&fichier).unwrap_or_default();
            if !projets::meme_texte(&actuel, &a.base) {
                return Err(anyhow::anyhow!(
                    "la fiche a changé dans le projet depuis cette modification : synchronise, puis refais-la"
                )
                .into());
            }
            if let Some(dossier) = fichier.parent() {
                std::fs::create_dir_all(dossier).map_err(anyhow::Error::from)?;
            }
            std::fs::write(&fichier, a.texte.replace("\r\n", "\n")).map_err(anyhow::Error::from)?;
            ok(projets::ingerer_categorie(db, a.projet_id, "fiche").await?)
        }

        // ---- Documents › Notes ------------------------------------------------
        // Écrire une note ne demande rien : c'est la base. L'échanger avec
        // `.solo/notes/` demande le disque — un appareil le **propose** (file).
        "lister_notes" => {
            let a: ProjetId = args(a)?;
            let chemin = chemin_projet(db, a.projet_id).await?;
            let mut vues = Vec::new();
            for n in projets::lister_notes(db, a.projet_id).await? {
                vues.push(vue_note(n, capacites.disque.then_some(chemin.as_str())));
            }
            ok(vues)
        }
        "obtenir_note" => {
            let a: ProjetCode = args(a)?;
            let chemin = chemin_projet(db, a.projet_id).await?;
            let n = projets::obtenir_note(db, a.projet_id, &a.code)
                .await?
                .ok_or_else(|| anyhow::anyhow!("aucune note « {} » dans ce projet", a.code))?;
            ok(vue_note(n, capacites.disque.then_some(chemin.as_str())))
        }
        "enregistrer_note" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                code: Option<String>,
                titre: String,
                corps: String,
            }
            let a: A = args(a)?;
            let chemin = chemin_projet(db, a.projet_id).await?;
            let n = projets::enregistrer_note(db, a.projet_id, a.code.as_deref(), &a.titre, &a.corps).await?;
            ok(vue_note(n, capacites.disque.then_some(chemin.as_str())))
        }
        "synchroniser_notes" => {
            exige(capacites.disque, "échanger les notes avec le projet")?;
            let a: ProjetId = args(a)?;
            ok(synchroniser_notes(db, a.projet_id).await?)
        }
        // Un conflit se tranche à la main : garder Solo écrit le fichier, garder
        // le projet relit le fichier. Rien n'est fusionné.
        "trancher_note" => {
            exige(capacites.disque, "écrire ou relire une note du projet")?;
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                code: String,
                garder: String,
            }
            let a: A = args(a)?;
            let chemin = chemin_projet(db, a.projet_id).await?;
            let fichier = fichier_note(&chemin, &a.code)?;
            match a.garder.as_str() {
                "solo" => {
                    let n = projets::obtenir_note(db, a.projet_id, &a.code)
                        .await?
                        .ok_or_else(|| anyhow::anyhow!("aucune note « {} » dans Solo", a.code))?;
                    ecrire_note(&fichier, &n.texte)?;
                    projets::recevoir_note(db, a.projet_id, &a.code, &n.texte).await?;
                }
                "projet" => {
                    let texte = std::fs::read_to_string(&fichier).map_err(anyhow::Error::from)?;
                    projets::recevoir_note(db, a.projet_id, &a.code, &texte).await?;
                }
                autre => return Err(anyhow::anyhow!("« garder » vaut solo ou projet, pas « {autre} »").into()),
            }
            let n = projets::obtenir_note(db, a.projet_id, &a.code)
                .await?
                .ok_or_else(|| anyhow::anyhow!("note introuvable"))?;
            ok(vue_note(n, Some(chemin.as_str())))
        }
        // Supprimer retire la note de Solo **et** du projet : sinon la prochaine
        // synchronisation la ferait revenir depuis le fichier.
        "supprimer_note" => {
            exige(capacites.disque, "supprimer le fichier de la note")?;
            let a: ProjetCode = args(a)?;
            let chemin = chemin_projet(db, a.projet_id).await?;
            let fichier = fichier_note(&chemin, &a.code)?;
            if fichier.is_file() {
                std::fs::remove_file(&fichier).map_err(anyhow::Error::from)?;
            }
            ok(projets::supprimer_note(db, a.projet_id, &a.code).await?)
        }
        // Un accès de plus dans `.solo/acces.md`, puis la catégorie relue. Aucune
        // valeur secrète : l'accès nomme ses clés, les valeurs voyagent scellées.
        "ajouter_acces" => {
            exige(capacites.disque, "écrire .solo/acces.md")?;
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                acces: projets::AccesNouveau,
            }
            let a: A = args(a)?;
            let chemin = chemin_projet(db, a.projet_id).await?;
            let fichier = std::path::Path::new(&chemin).join(".solo").join("acces.md");
            let existant = std::fs::read_to_string(&fichier).ok();
            let (texte, code) = projets::ajouter_acces(existant.as_deref(), &a.acces)?;
            if let Some(dossier) = fichier.parent() {
                std::fs::create_dir_all(dossier).map_err(anyhow::Error::from)?;
            }
            std::fs::write(&fichier, texte).map_err(anyhow::Error::from)?;
            projets::ingerer_categorie(db, a.projet_id, "acces").await?;
            ok(code)
        }
        // Une application locale de la machine (`http://dev.test`), ouverte
        // depuis le téléphone par le tunnel : l'agent la relaie sur un port de
        // son adresse Tailscale, et rend un lien signé.
        //
        // SECURITY: aucune adresse n'est prise de l'appelant — seulement le
        // code d'un accès **déclaré** dans `.solo/acces.md`, dont l'adresse doit
        // passer `cible_locale` (boucle locale, `http://`). Le relais n'écoute
        // que sur l'adresse de la porte Tailscale, n'existe que tant qu'elle est
        // ouverte, et refuse toute requête sans le secret du lien. Pas
        // d'`exige` : relayer n'exécute rien et n'écrit rien sur le disque, et
        // c'est justement l'appareil qui en a besoin.
        "ouvrir_relais" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                acces: String,
            }
            let a: A = args(a)?;
            let adresse = projets::adresse_acces(db, a.projet_id, &a.acces)
                .await?
                .ok_or_else(|| anyhow::anyhow!("accès introuvable : « {} »", a.acces))?;
            let cible = projets::cible_locale(&adresse).ok_or_else(|| {
                anyhow::anyhow!(
                    "« {adresse} » n'est pas une application locale de la machine : elle s'ouvre directement."
                )
            })?;
            let ip = crate::reseau::porte_ouverte().map(|p| p.ip()).ok_or_else(|| {
                anyhow::anyhow!(
                    "Le tunnel est fermé : l'application locale n'est joignable que par Tailscale, avec un appareil jumelé."
                )
            })?;
            let lien = crate::relais::ouvrir(ip, a.projet_id, &a.acces, cible).await?;
            ok(lien)
        }
        // L'exécutable d'un accès livré en build, téléchargé au téléphone : un
        // lien de courte durée sur la porte Tailscale.
        //
        // SECURITY: l'appelant ne donne qu'un code d'accès ; le fichier est
        // celui que `.solo/acces.md` déclare, vérifié par `build::executable`
        // (extension d'exécutable, dans le dossier du projet). Pas d'`exige` :
        // servir un paquet déclaré n'écrit rien et n'exécute rien, et c'est
        // l'appareil qui en a besoin — comme `/solo.apk`.
        "lien_build" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                acces: String,
            }
            let a: A = args(a)?;
            let projet = projets::obtenir_projet(db, a.projet_id)
                .await?
                .ok_or_else(|| anyhow::anyhow!("projet introuvable : {}", a.projet_id))?;
            let build = projets::build_acces(db, a.projet_id, &a.acces).await?;
            let exe = crate::build::executable(&projet.chemin, &projet.nom, &a.acces, build)?;
            let porte = crate::reseau::porte_ouverte().ok_or_else(|| {
                anyhow::anyhow!(
                    "Le tunnel est fermé : le téléchargement passe par Tailscale, avec un appareil jumelé."
                )
            })?;
            ok(json!({
                "lien": crate::build::lien(porte, &exe),
                "nom": exe.nom,
                "version": exe.version,
                "taille": exe.taille,
            }))
        }
        // Le même exécutable, lancé sur la machine (un APK y est montré dans
        // son dossier : Windows ne l'ouvre pas).
        "lancer_build" => {
            exige(capacites.runner, "lancer un exécutable")?;
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                acces: String,
            }
            let a: A = args(a)?;
            let projet = projets::obtenir_projet(db, a.projet_id)
                .await?
                .ok_or_else(|| anyhow::anyhow!("projet introuvable : {}", a.projet_id))?;
            let build = projets::build_acces(db, a.projet_id, &a.acces).await?;
            let exe = crate::build::executable(&projet.chemin, &projet.nom, &a.acces, build)?;
            crate::build::lancer(&exe.fichier)?;
            ok(json!({ "nom": exe.nom, "version": exe.version }))
        }
        // Une séquence de `.solo/script/` : neuve, ou allongée d'étapes au bout.
        // Le texte sous le front-matter ne bouge pas.
        "ajouter_script" => {
            exige(capacites.disque, "écrire dans .solo/script/")?;
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                script: projets::ScriptNouveau,
            }
            let a: A = args(a)?;
            let nom = projets::nom_script(&a.script.nom)?;
            let chemin = chemin_projet(db, a.projet_id).await?;
            let fichier = std::path::Path::new(&chemin)
                .join(".solo")
                .join("script")
                .join(format!("{nom}.md"));
            let existant = std::fs::read_to_string(&fichier).ok();
            let (texte, ajoutees) = projets::ajouter_script(existant.as_deref(), &a.script)?;
            if let Some(dossier) = fichier.parent() {
                std::fs::create_dir_all(dossier).map_err(anyhow::Error::from)?;
            }
            std::fs::write(&fichier, texte).map_err(anyhow::Error::from)?;
            projets::ingerer_categorie(db, a.projet_id, "script").await?;
            ok(ajoutees)
        }
        // Le parseur de l'ingestion, pour l'aperçu de l'éditeur : ce qui s'affiche
        // est ce que Solo comprendra. Pur, aucune écriture.
        "analyser_connaissance" => {
            #[derive(Deserialize)]
            struct A {
                textes: Vec<String>,
            }
            let a: A = args(a)?;
            ok(a.textes.iter().map(|t| projets::apercu_connaissance(t)).collect::<Vec<_>>())
        }
        // Ce que désigne chaque `[[code]]` du projet.
        "cibles_mentions" => {
            let a: ProjetId = args(a)?;
            ok(projets::cibles_mentions(db, a.projet_id).await?)
        }

        "resoudre_relations" => {
            let a: ProjetId = args(a)?;
            ok(projets::resoudre_relations(db, a.projet_id).await?)
        }
        "auditer_base" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                connexion: projets::ConnexionBd,
            }
            let a: A = args(a)?;
            ok(projets::auditer(db, a.projet_id, &a.connexion).await?)
        }

        // ---- Découverte et scaffolding ---------------------------------------
        "scanner_repertoire" => {
            exige(capacites.disque, "parcourir un dossier de la machine")?;
            #[derive(Deserialize)]
            struct A {
                racine: String,
            }
            let a: A = args(a)?;
            ok(projets::scanner(db, &a.racine).await?)
        }
        "importer_projets" => {
            #[derive(Deserialize)]
            struct A {
                projets: Vec<projets::ImportProjet>,
            }
            let a: A = args(a)?;
            ok(projets::importer(db, &a.projets).await?)
        }
        // Écrit `.solo/` et `.claude/` dans le dossier du projet.
        "generer_squelette_projet" => {
            exige(capacites.disque, "écrire le squelette du projet")?;
            #[derive(Deserialize)]
            struct A {
                infos: projets::InfosSquelette,
                cible: Option<String>,
            }
            let a: A = args(a)?;
            ok(projets::generer_squelette(&a.infos, a.cible.as_deref())?)
        }
        "etat_squelette_projet" => {
            let a: Chemin = args(a)?;
            ok(projets::squelette_existe(&a.chemin))
        }
        // Les gabarits de `.claude/` d'un projet existant, remis à jour. L'aperçu
        // d'abord (rien n'est écrit), puis l'application, après confirmation
        // côté interface : remplacer un fichier efface ce qu'on y avait changé.
        "comparer_gabarits_projet" => {
            exige(capacites.disque, "lire les fichiers du projet")?;
            let a: ProjetId = args(a)?;
            ok(projets::comparer_gabarits_projet(db, a.projet_id).await?)
        }
        "maj_gabarits_projet" => {
            exige(capacites.disque, "écrire les fichiers du projet")?;
            let a: ProjetId = args(a)?;
            ok(projets::mettre_a_jour_gabarits_projet(db, a.projet_id).await?)
        }

        // ---- Ce qui n'est pas entré, et pourquoi ------------------------------
        "lister_anomalies" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::anomalie::lister(db, a.projet_id).await?)
        }
        "compter_anomalies" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::anomalie::compter(db, a.projet_id).await?)
        }

        // ---- Désignations lisibles → identités (le point de résolution) -------
        "lister_alias" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::alias::lister(db, a.projet_id).await?)
        }
        "resoudre_alias" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                code: String,
            }
            let a: A = args(a)?;
            ok(solo_core::alias::resoudre(db, a.projet_id, &a.code).await?)
        }

        // ---- Socle déclaratif embarqué (`archi-portee-cascade`) ----------------
        // Idempotent : on l'applique au démarrage sans se demander si c'est le
        // premier. Un projet le surcharge sans le remplacer.
        "amorcer_socle" => ok(solo_core::socle::amorcer(db).await?),
        "charger_socle_projet" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::socle::charger_projet(db, a.projet_id).await?)
        }

        // ---- Couche de présentation (idéation `intrafassage`) ------------------
        // Le cœur décide, le client rend. Ces commandes ne renvoient jamais de
        // composant : elles renvoient des **noms de cibles** que le client sait
        // relire (`intra-composant-nomme`).
        "amorcer_socle_presentation" => ok(solo_core::socle_presentation::amorcer(db).await?),
        "squelette_projet" => {
            let a: EcranProjet = args(a)?;
            // Le local se refait à l'ouverture d'un projet, jamais avant
            // (`intra-resolution-gardee`).
            solo_core::resolution::ouvrir_projet(db, a.projet_id).await?;
            ok(solo_core::squelette::assembler(
                db,
                a.projet_id,
                moment_de(a.moment.as_deref()),
                &a.capacites,
            )
            .await?)
        }
        "carte_projet" => {
            let a: EcranProjet = args(a)?;
            ok(solo_core::carte::du_projet(
                db,
                a.projet_id,
                moment_de(a.moment.as_deref()),
                &a.capacites,
            )
            .await?)
        }
        "distances_projet" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::distance::mesurer(db, a.projet_id).await?)
        }
        "catalogue_modules" => ok(solo_core::contexte_global::catalogue(db).await?),
        "proposer_organisation" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::proposition::proposer_tout(db, a.projet_id).await?)
        }
        "decider_organisation" => {
            #[derive(Deserialize)]
            struct A {
                id: i64,
                reponse: String,
            }
            let a: A = args(a)?;
            ok(solo_core::proposition::decider(db, a.id, &a.reponse).await?)
        }
        "historique_organisation" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::proposition::historique(db, a.projet_id).await?)
        }
        "motifs_projet" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::motif::du_projet(db, a.projet_id).await?)
        }
        "noter_usage" => {
            #[derive(Deserialize)]
            struct A {
                niveau: String,
                cible: String,
                #[serde(default)]
                projet_id: Option<i64>,
                issue: String,
            }
            let a: A = args(a)?;
            let issue = solo_core::usage::Issue::depuis_code(&a.issue).ok_or_else(|| {
                anyhow::anyhow!("issue d'usage inconnue : « {} » (ouvert, retenu, abandonne)", a.issue)
            })?;
            ok(solo_core::usage::noter(db, &a.niveau, &a.cible, a.projet_id, issue).await?)
        }
        "clore_invitation" => {
            #[derive(Deserialize)]
            struct A {
                id: i64,
                statut: String,
            }
            let a: A = args(a)?;
            ok(solo_core::invite::clore(db, a.id, &a.statut).await?)
        }
        "lister_groupes" => ok(solo_core::groupe::lister_avec_membres(db).await?),
        "lister_sujets" => ok(solo_core::sujet::lister(db, None).await?),
        // Le contexte **local** d'une page : ce qu'elle déclare montrer, après
        // cascade socle → projet (`intra-contexte-local`).
        "contexte_local_page" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                module: String,
                page: String,
            }
            let a: A = args(a)?;
            ok(solo_core::contexte_local::composants(db, a.projet_id, &a.module, &a.page).await?)
        }
        "pages_du_module" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                module: String,
            }
            let a: A = args(a)?;
            ok(solo_core::contexte_local::pages(db, a.projet_id, &a.module).await?)
        }

        // ---- Vocabulaire contrôlé des ingrédients (`archi-concept-vocabulaire`)
        // Déclarer est un **acte délibéré** : il n'existe pas de création
        // implicite, et c'est toute la différence avec `type_connaissance`.
        "declarer_concept" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(flatten)]
                concept: solo_core::concept::NouveauConcept,
            }
            let a: A = args(a)?;
            ok(solo_core::concept::declarer(db, &a.concept).await?)
        }
        "lister_concepts" => ok(solo_core::concept::lister(db).await?),
        "retirer_concept" => {
            #[derive(Deserialize)]
            struct A {
                code: String,
            }
            let a: A = args(a)?;
            ok(solo_core::concept::retirer(db, &a.code).await?)
        }

        // ---- Recettes : décider devient comparer (`archi-recette`) -------------
        "declarer_recette" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(flatten)]
                recette: solo_core::recette::NouvelleRecette,
            }
            let a: A = args(a)?;
            ok(solo_core::recette::declarer(db, &a.recette).await?)
        }
        "lister_recettes" => ok(solo_core::recette::lister(db).await?),
        // Le vocabulaire fermé des verbes, annoté de ce que CE déploiement sait
        // faire : un seul vocabulaire partout, une disponibilité qui varie.
        "lister_verbes" => ok(crate::capacites::verbes(capacites)),
        "retirer_recette" => {
            #[derive(Deserialize)]
            struct A {
                code: String,
            }
            let a: A = args(a)?;
            ok(solo_core::recette::retirer(db, &a.code).await?)
        }
        // Le constat : ce qui manque, par simple soustraction.
        "etat_recette" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                code: String,
            }
            let a: A = args(a)?;
            ok(solo_core::recette::etat(db, a.projet_id, &a.code).await?)
        }

        // ---- Table de routage : qui sait livrer quoi, à quel coût --------------
        "declarer_fournisseur" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(flatten)]
                fournisseur: solo_core::fournisseur::NouveauFournisseur,
            }
            let a: A = args(a)?;
            ok(solo_core::fournisseur::declarer(db, &a.fournisseur).await?)
        }
        "lister_fournisseurs" => ok(solo_core::fournisseur::lister(db).await?),
        "retirer_fournisseur" => {
            let a: Id = args(a)?;
            ok(solo_core::fournisseur::retirer(db, a.id).await?)
        }
        // Ce qui manque à une recette, et par où l'obtenir. Rien n'est exécuté.
        // `moment` inverse la priorité des deux coûts (`archi-cout-attention`) :
        // au repos on épargne la machine, en pleine exécution on épargne
        // l'attention. Absent = repos, le cas d'un écran qu'on regarde.
        "plan_recette" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                code: String,
                #[serde(default)]
                moment: solo_core::fournisseur::Moment,
            }
            let a: A = args(a)?;
            ok(solo_core::fournisseur::plan(db, a.projet_id, &a.code, a.moment).await?)
        }

        // ---- Questions et propositions (`archi-questions`) ---------------------
        // La seule voie qui ne se dégrade sur aucun support : demander marche
        // dans une fenêtre, un navigateur, un téléphone.
        "lister_sollicitations" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                #[serde(default)]
                statut: Option<String>,
            }
            let a: A = args(a)?;
            ok(solo_core::sollicitation::lister(db, a.projet_id, a.statut.as_deref()).await?)
        }
        "poser_sollicitation" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                #[serde(flatten)]
                demande: solo_core::sollicitation::NouvelleSollicitation,
            }
            let a: A = args(a)?;
            ok(solo_core::sollicitation::poser(db, a.projet_id, &a.demande).await?)
        }
        // Transforme un plan en demandes : une par manque dont la voie la moins
        // coûteuse est une question. Idempotent — rien ne s'empile.
        "preparer_recette" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                code: String,
                #[serde(default)]
                moment: solo_core::fournisseur::Moment,
            }
            let a: A = args(a)?;
            let plan = solo_core::fournisseur::plan(db, a.projet_id, &a.code, a.moment).await?;
            ok(solo_core::sollicitation::depuis_plan(db, a.projet_id, &plan).await?)
        }
        "repondre_sollicitation" => {
            #[derive(Deserialize)]
            struct A {
                id: i64,
                reponse: String,
            }
            let a: A = args(a)?;
            ok(solo_core::sollicitation::repondre(db, a.id, &a.reponse).await?)
        }
        "refuser_sollicitation" => {
            let a: Id = args(a)?;
            ok(solo_core::sollicitation::refuser(db, a.id).await?)
        }
        // Un refus n'est pas une condamnation : on peut rouvrir, mais seulement
        // par un geste explicite — jamais par le prochain affichage.
        "rouvrir_sollicitation" => {
            let a: Id = args(a)?;
            ok(solo_core::sollicitation::rouvrir(db, a.id).await?)
        }

        // ---- L'impasse devient une instruction (`archi-prompt`) ----------------
        // Solo n'écrit pas le texte : il **assemble** ce qu'il sait et déclare
        // le format de retour. La compréhension vient du format, pas d'une IA.
        "instruction_recette" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                code: String,
                #[serde(default)]
                moment: solo_core::fournisseur::Moment,
            }
            let a: A = args(a)?;
            ok(solo_core::prompt::pour_recette(db, a.projet_id, &a.code, a.moment).await?)
        }
        // Relit une réponse au format déclaré et range ce qui est rangeable.
        "ranger_reponse" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                code: String,
                reponse: String,
                #[serde(default)]
                moment: solo_core::fournisseur::Moment,
            }
            let a: A = args(a)?;
            let prompt =
                solo_core::prompt::pour_recette(db, a.projet_id, &a.code, a.moment).await?;
            ok(solo_core::prompt::ranger(db, a.projet_id, &prompt, &a.reponse).await?)
        }

        // ---- Dérouler une recette (le dernier maillon) -------------------------
        // Quatre vérifications avant le premier geste : prête, capable,
        // arguments résolus, irréversible confirmé. Sans confirmation, on rend
        // la liste de ce qui serait fait — et on ne fait rien.
        "executer_recette" => {
            let a: crate::execution::Demande = args(a)?;
            ok(crate::execution::executer(db, capacites, &a).await?)
        }

        // ---- Auto-audit des déclarations (`archi-signature-recette`) -----------
        // Porte sur les déclarations, qui sont globales — contrairement aux
        // anomalies, qui portent sur les données d'un projet.
        "auditer_declarations" => ok(solo_core::observation::auditer(db).await?),
        "lister_observations" => ok(solo_core::observation::lister(db).await?),
        // Ce qui dépend d'une déclaration, avant d'y toucher : la peur de
        // supprimer est ce qui fait grossir la couche déclarative.
        "analyser_impact" => {
            #[derive(Deserialize)]
            struct A {
                genre: String,
                sujet: String,
            }
            let a: A = args(a)?;
            ok(solo_core::impact::analyser(db, &a.genre, &a.sujet).await?)
        }

        // ---- Fichiers confiés (`archi-fichier-depot`) --------------------------
        // Le fichier atterrit dans les ressources du projet ; la base garde une
        // **référence**, jamais les octets.
        "confier_fichier" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                chemin: String,
                #[serde(default)]
                nom: Option<String>,
                /// Le lot où ranger : un lot compte pour **une** entrée (S54).
                #[serde(default)]
                dossier: Option<String>,
            }
            let a: A = args(a)?;
            ok(crate::assets::confier(
                db,
                capacites,
                a.projet_id,
                &a.chemin,
                a.nom.as_deref(),
                a.dossier.as_deref(),
            )
            .await?)
        }
        "lister_assets" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::asset::lister(db, a.projet_id).await?)
        }
        // Ce qui n'est encore nulle part ailleurs que sur cette machine.
        "assets_seulement_locaux" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(default)]
                projet_id: Option<i64>,
            }
            let a: A = args(a)?;
            ok(solo_core::asset::seulement_locaux(db, a.projet_id).await?)
        }
        // ---- Quotas de rangement et de poids (`archi-quota-assets`) ------------
        // Deux quotas de natures distinctes, deux seuils chacun. Consultable :
        // un quota qu'on ne peut pas voir ne se découvre qu'en le dépassant.
        "etat_quota_assets" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::quota::etat(db, a.projet_id).await?)
        }

        // ---- Ne garder que ce qui sert (`archi-extraction-utile`) --------------
        // L'instruction que la personne porte elle-même : Solo ne regarde pas les
        // images, il assemble ce qu'il sait et le format de retour.
        "instruction_elagage" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::elagage::instruction(db, a.projet_id).await?)
        }
        // **Proposer** : rien n'est retiré, tous les fichiers sont encore là.
        "proposer_elagage" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                #[serde(default)]
                instruction: String,
                /// La réponse rapportée, au format `garder = <nom>`.
                #[serde(default)]
                reponse: String,
            }
            let a: A = args(a)?;
            let garder = solo_core::elagage::lire_reponse(&a.reponse);
            ok(solo_core::elagage::proposer(db, a.projet_id, &a.instruction, &garder).await?)
        }
        "lister_elagages" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::elagage::lister(db, a.projet_id).await?)
        }
        // **Valider** : le seul endroit où un fichier confié disparaît.
        "valider_elagage" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                elagage_id: i64,
                #[serde(default)]
                garder_tout: bool,
            }
            let a: A = args(a)?;
            ok(crate::assets::appliquer_elagage(db, a.projet_id, a.elagage_id, a.garder_tout)
                .await?)
        }

        // Un fichier utile ici et absent est un **ingrédient résolvable** : on
        // suit les solutions déclarées, sans rien promettre.
        "recuperer_asset" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                asset_id: i64,
                #[serde(default)]
                moment: solo_core::fournisseur::Moment,
            }
            let a: A = args(a)?;
            ok(crate::assets::recuperer(db, a.projet_id, a.asset_id, a.moment).await?)
        }
        // Pousser est tourné vers l'extérieur : sans confirmation, on rend la
        // liste de ce qui serait fait et on ne fait rien (security.md §6).
        "pousser_asset" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                asset_id: i64,
                #[serde(default)]
                confirme: bool,
            }
            let a: A = args(a)?;
            ok(crate::assets::pousser(db, a.projet_id, a.asset_id, a.confirme).await?)
        }

        // ---- La troisième issue (`archi-action-deportee`) ----------------------
        // Faire ici, déporter, ou masquer — dans cet ordre. Le masquage n'arrive
        // que si **aucun agent connu** n'en est capable.
        "executer_ou_deporter" => {
            let a: crate::execution::Demande = args(a)?;
            ok(crate::execution::executer_ou_deporter(db, capacites, &a).await?)
        }
        "declarer_agent" => {
            #[derive(Deserialize)]
            struct A {
                agent: solo_core::deport::NouvelAgent,
            }
            let a: A = args(a)?;
            ok(solo_core::deport::declarer_agent(db, &a.agent).await?)
        }
        "lister_agents" => ok(solo_core::deport::agents(db).await?),
        "file_deport" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(default)]
                statut: Option<String>,
            }
            let a: A = args(a)?;
            ok(solo_core::deport::file(db, a.statut.as_deref()).await?)
        }
        // Ce dont personne n'a encore été prévenu : une action finie que personne
        // ne connaît ne vaut pas mieux qu'un échec.
        "deports_a_annoncer" => ok(solo_core::deport::a_annoncer(db).await?),
        "annoncer_deport" => {
            let a: Id = args(a)?;
            ok(solo_core::deport::annoncer(db, a.id).await?)
        }
        "terminer_deport" => {
            #[derive(Deserialize)]
            struct A {
                id: i64,
                aboutie: bool,
                #[serde(default)]
                resultat: String,
            }
            let a: A = args(a)?;
            ok(solo_core::deport::terminer(db, a.id, a.aboutie, &a.resultat).await?)
        }

        // ---- Reprise après échec partiel (`archi-reprise`) ---------------------
        // Monte l'échelle d'une recette composite. Un étage qui échoue arrête la
        // montée et ne défait rien : ni tout jeter, ni laisser croire au succès.
        "executer_composition" => {
            let a: crate::execution::Demande = args(a)?;
            ok(crate::execution::executer_compose(db, capacites, &a).await?)
        }
        // Ce qu'il faudrait dérouler, et dans quel ordre. N'exécute rien.
        "echelle_recette" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                code: String,
            }
            let a: A = args(a)?;
            ok(solo_core::reprise::echelle(db, a.projet_id, &a.code).await?)
        }
        // Les compositions restées en chemin — « signaler comme incomplète ».
        "executions_incompletes" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(default)]
                projet_id: Option<i64>,
            }
            let a: A = args(a)?;
            ok(solo_core::reprise::incompletes(db, a.projet_id).await?)
        }
        "historique_executions" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                #[serde(default)]
                recette: Option<String>,
            }
            let a: A = args(a)?;
            ok(solo_core::reprise::historique(db, a.projet_id, a.recette.as_deref()).await?)
        }

        // ---- Seconde entrée de l'orchestrateur (`archi-orchestrateur-journal`)
        // Lit le journal, écarte ce qui est dérivé, **dépose** les réactions.
        // N'exécute rien : l'écriture n'attend jamais.
        "reagir_au_journal" => {
            let a: ProjetId = args(a)?;
            let magasin = solo_core::magasin::MagasinSqlite::nouveau(db);
            ok(solo_core::orchestrateur::reagir(db, &magasin, a.projet_id).await?)
        }
        "reactions_en_attente" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(default)]
                projet_id: Option<i64>,
            }
            let a: A = args(a)?;
            ok(solo_core::orchestrateur::en_attente(db, a.projet_id).await?)
        }
        // Une réaction se clôt (`faite` ou `abandonnee`), elle ne disparaît pas.
        "clore_reaction" => {
            #[derive(Deserialize)]
            struct A {
                id: i64,
                statut: String,
            }
            let a: A = args(a)?;
            ok(solo_core::orchestrateur::clore(db, a.id, &a.statut).await?)
        }

        // ---- Le journal comme canal d'observation (`archi-journal-notification`)
        // Les couches hautes **demandent** ce qui a changé depuis leur dernier
        // passage ; le magasin, lui, ignore toujours qui le lit.
        "s_abonner_journal" => {
            #[derive(Deserialize)]
            struct A {
                nom: String,
                #[serde(default = "maintenant")]
                depart: solo_core::journal::Depart,
            }
            fn maintenant() -> solo_core::journal::Depart {
                solo_core::journal::Depart::Maintenant
            }
            let a: A = args(a)?;
            let magasin = solo_core::magasin::MagasinSqlite::nouveau(db);
            ok(solo_core::journal::s_abonner(db, &magasin, &a.nom, a.depart).await?)
        }
        "nouveautes_journal" => {
            #[derive(Deserialize)]
            struct A {
                nom: String,
            }
            let a: A = args(a)?;
            let magasin = solo_core::magasin::MagasinSqlite::nouveau(db);
            ok(solo_core::journal::nouveautes(db, &magasin, &a.nom).await?)
        }
        // Le curseur n'avance que sur accusé : perdre est pire que revoir.
        "accuser_journal" => {
            #[derive(Deserialize)]
            struct A {
                nom: String,
                rang: i64,
            }
            let a: A = args(a)?;
            ok(solo_core::journal::accuser(db, &a.nom, a.rang).await?)
        }
        "abonnes_journal" => ok(solo_core::journal::abonnes(db).await?),

        // ---- Une divergence devient une question (`archi-sync-conflit-question`)
        // Aucune fusion automatique : Solo présente et laisse trancher.
        "poser_divergence" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                autre_magasin: String,
                autre: solo_core::horloge::Horloge,
            }
            let a: A = args(a)?;
            let magasin = solo_core::magasin::MagasinSqlite::nouveau(db);
            let moi = solo_core::horloge::identite(db).await?;
            let mienne = solo_core::horloge::horloge(db, &magasin).await?;
            let verdict = solo_core::horloge::comparer(&mienne, &a.autre);
            ok(solo_core::divergence::poser(db, a.projet_id, &moi, &a.autre_magasin, &verdict).await?)
        }
        "trancher_divergence" => {
            #[derive(Deserialize)]
            struct A {
                id: i64,
                retenu: String,
            }
            let a: A = args(a)?;
            ok(solo_core::divergence::trancher(db, a.id, &a.retenu).await?)
        }
        "divergences_en_attente" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::divergence::en_attente(db, a.projet_id).await?)
        }

        // ---- Compteur par magasin (`archi-sync-compteur`) ----------------------
        // L'identité de ce magasin-ci, créée une fois et jamais réattribuée.
        "identite_magasin" => ok(solo_core::horloge::identite(db).await?),
        // Ce que ce magasin connaît : un rang par magasin rencontré.
        "horloge_locale" => {
            let magasin = solo_core::magasin::MagasinSqlite::nouveau(db);
            ok(solo_core::horloge::horloge(db, &magasin).await?)
        }
        // Comparaison par **inclusion** avec une horloge reçue d'ailleurs.
        // Aucune date, aucun arbitre : la divergence est signalée, pas tranchée.
        "comparer_horloge" => {
            #[derive(Deserialize)]
            struct A {
                autre: solo_core::horloge::Horloge,
            }
            let a: A = args(a)?;
            let magasin = solo_core::magasin::MagasinSqlite::nouveau(db);
            let mienne = solo_core::horloge::horloge(db, &magasin).await?;
            ok(solo_core::horloge::comparer(&mienne, &a.autre))
        }

        // ---- Le journal raconte (`archi-sync-journal`) -------------------------
        // Ce qui s'est passé depuis un rang, en phrases. Un état ne le dirait pas :
        // deux magasins identiques ont pu y arriver autrement.
        "recit_journal" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(default)]
                depuis: Option<i64>,
            }
            let a: A = args(a)?;
            let magasin = solo_core::magasin::MagasinSqlite::nouveau(db);
            ok(solo_core::journal::recit(&magasin, a.depuis).await?)
        }

        // ---- Ce qui voyage (`archi-sync-extraction`) ---------------------------
        // Le classement table par table, raisons comprises. En lecture seule :
        // élargir le périmètre demande de modifier du code relu.
        "perimetre_synchronisation" => ok(solo_core::extraction::CLASSEMENT),
        // Ce qui a changé depuis un rang, réduit à ce qui a le droit de sortir.
        "extraire_pour_synchronisation" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(default)]
                depuis: Option<i64>,
            }
            let a: A = args(a)?;
            let magasin = solo_core::magasin::MagasinSqlite::nouveau(db);
            ok(solo_core::extraction::extraire(db, &magasin, a.depuis).await?)
        }

        // ---- Budget d'interruptions (`archi-budget-sollicitation`) -------------
        // Le budget est **global** : la personne interrompue est la même sur les
        // quarante projets, donc le compteur aussi.
        "budget_sollicitations" => ok(solo_core::budget::etat(db).await?),
        // Émet ce que le budget permet, et dit ce qui attend. Rien ne disparaît.
        "emettre_sollicitations" => ok(solo_core::budget::emettre(db).await?),
        // L'endroit consultable à la demande.
        "sollicitations_en_attente" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(default)]
                projet_id: Option<i64>,
            }
            let a: A = args(a)?;
            ok(solo_core::budget::en_attente(db, a.projet_id).await?)
        }

        // ---- Mesure d'usage et de coût réel (`archi-mesure-fiabilite`) ---------
        // Les compteurs bruts : exécutions, aboutissements, échecs, temps cumulé.
        "lister_mesures" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(default)]
                genre: Option<String>,
            }
            let a: A = args(a)?;
            ok(solo_core::mesure::lister(db, a.genre.as_deref()).await?)
        }
        // Les voies d'un concept classées sur ce qui a été **mesuré** plutôt que
        // sur ce qui a été supposé — et la liste de ce que la mesure a corrigé,
        // pour que la décision reste explicable.
        "voies_corrigees" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                concept: String,
                #[serde(default)]
                moment: solo_core::fournisseur::Moment,
            }
            let a: A = args(a)?;
            ok(solo_core::mesure::voies_corrigees(db, a.projet_id, &a.concept, a.moment).await?)
        }

        // ---- Déclencheurs déclarés (`archi-declencheur`) -----------------------
        // Une condition et la recette qu'elle lance, **en donnée**. `evaluer`
        // constate ce qui est satisfait ; il n'exécute rien.
        "declarer_declencheur" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(flatten)]
                declencheur: solo_core::declencheur::NouveauDeclencheur,
            }
            let a: A = args(a)?;
            ok(solo_core::declencheur::declarer(db, &a.declencheur).await?)
        }
        "lister_declencheurs" => ok(solo_core::declencheur::lister(db).await?),
        "retirer_declencheur" => {
            #[derive(Deserialize)]
            struct A {
                code: String,
            }
            let a: A = args(a)?;
            ok(solo_core::declencheur::retirer(db, &a.code).await?)
        }
        "evaluer_declencheurs" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::declencheur::evaluer(db, a.projet_id).await?)
        }

        // ---- Durée de validité (`archi-fraicheur`) -----------------------------
        // Une valeur périmée est traitée exactement comme absente — et signalée
        // plutôt qu'effacée : on ne paie pas un calcul dont personne n'a besoin.
        "declarer_validite" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(flatten)]
                validite: solo_core::fraicheur::NouvelleValidite,
            }
            let a: A = args(a)?;
            ok(solo_core::fraicheur::declarer(db, &a.validite).await?)
        }
        "lister_validites" => ok(solo_core::fraicheur::lister(db).await?),
        "retirer_validite" => {
            #[derive(Deserialize)]
            struct A {
                concept: String,
            }
            let a: A = args(a)?;
            ok(solo_core::fraicheur::retirer(db, &a.concept).await?)
        }
        "lister_perimes" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::fraicheur::perimes(db, a.projet_id).await?)
        }

        // ---- Les sept états publiés (`archi-etats-restitution`) ----------------
        // Calculés ici, une fois. Une vue qui redéduirait « périmé » franchirait
        // la frontière — et inventerait sa propre version de la vérité.
        "etat_ingredient" => {
            let a: ProjetCle = args(a)?;
            ok(solo_core::restitution::etat(db, a.projet_id, &a.cle).await?)
        }
        "etats_recette" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                code: String,
            }
            let a: A = args(a)?;
            ok(solo_core::restitution::etats_recette(db, a.projet_id, &a.code).await?)
        }
        "etats_projet" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::restitution::etats_projet(db, a.projet_id).await?)
        }

        // ---- Canaux de sortie (`archi-canal-sortie`) ---------------------------
        // Le miroir des fournisseurs : un service tiers est une entrée quand on
        // l'interroge, un canal quand on lui parle.
        "declarer_canal" => {
            #[derive(Deserialize)]
            struct A {
                #[serde(flatten)]
                canal: solo_core::canal::NouveauCanal,
                #[serde(default)]
                projet_id: Option<i64>,
            }
            let a: A = args(a)?;
            ok(solo_core::canal::declarer_pour(db, &a.canal, a.projet_id).await?)
        }
        "lister_canaux" => ok(solo_core::canal::lister(db).await?),
        "retirer_canal" => {
            let a: Id = args(a)?;
            ok(solo_core::canal::retirer(db, a.id).await?)
        }
        "destinataires" => {
            let a: ProjetCle = args(a)?;
            ok(solo_core::canal::destinataires(db, a.projet_id, &a.cle).await?)
        }

        // ---- Contexte déjà filtré (`archi-contexte-requete`) -------------------
        // La règle de sélection a un nom et vit à un seul endroit ; l'interface
        // ne trie plus après coup. `filtre` accepte aussi un nom de préréglage.
        "demander_contexte" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                #[serde(default)]
                filtre: Option<solo_core::contexte::Filtre>,
                #[serde(default)]
                preregle: Option<String>,
            }
            let a: A = args(a)?;
            let filtre = match a.preregle.as_deref() {
                Some("a-faire") => solo_core::contexte::Filtre::a_faire(),
                Some("bloquant") => solo_core::contexte::Filtre::bloquant(),
                Some("acquis") => solo_core::contexte::Filtre::acquis(),
                Some("en-attente") => solo_core::contexte::Filtre::en_attente(),
                Some(autre) => {
                    return Err(anyhow::anyhow!(
                        "préréglage inconnu : « {autre} ». Attendu : a-faire, bloquant,                          acquis, en-attente."
                    )
                    .into())
                }
                None => a.filtre.unwrap_or_default(),
            };
            ok(solo_core::contexte::demander(db, a.projet_id, &filtre).await?)
        }

        // ---- Mémoire : ce que Solo sait déjà, concept par concept --------------
        "noter_valeur" => {
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                concept: String,
                valeur: String,
                #[serde(default)]
                origine: Option<String>,
            }
            let a: A = args(a)?;
            ok(solo_core::memoire::noter(
                db,
                a.projet_id,
                &a.concept,
                &a.valeur,
                a.origine.as_deref().unwrap_or("saisie"),
            )
            .await?)
        }
        "oublier_valeur" => {
            let a: ProjetCle = args(a)?;
            ok(solo_core::memoire::oublier(db, a.projet_id, &a.cle).await?)
        }
        "lister_memoire" => {
            let a: ProjetId = args(a)?;
            ok(solo_core::memoire::lister(db, a.projet_id).await?)
        }

        // ---- Registre déclaratif : des listes devenues de la donnée ------------
        "lister_registre" => {
            #[derive(Deserialize)]
            struct A {
                registre: String,
            }
            let a: A = args(a)?;
            ok(solo_core::registre::lister(db, &a.registre).await?)
        }
        "definir_entree_registre" => {
            #[derive(Deserialize)]
            struct A {
                entree: solo_core::registre::NouvelleEntree,
            }
            let a: A = args(a)?;
            ok(solo_core::registre::definir(db, &a.entree).await?)
        }
        "desactiver_entree_registre" => {
            #[derive(Deserialize)]
            struct A {
                registre: String,
                code: String,
            }
            let a: A = args(a)?;
            ok(solo_core::registre::desactiver(db, &a.registre, &a.code).await?)
        }

        // ---- Ce dont cet agent est capable ------------------------------------
        "capacites" => ok(capacites),

        // ---- Appareils jumelés (accès mobile par Tailscale) ---------------
        // Réservées à la machine : la porte réseau les refuse
        // (`RESERVEES_MACHINE`, `http::commande_appareil`).
        "jumeler_appareil" => {
            #[derive(Deserialize)]
            struct A {
                nom: String,
            }
            let a: A = args(a)?;
            // Sans Tailscale, le téléphone n'aurait aucune adresse où joindre
            // l'agent : on ne fabrique pas un jeton qui ne mène nulle part.
            let ip = crate::reseau::adresse_tailscale().ok_or_else(|| {
                anyhow::anyhow!(
                    "Tailscale n'est pas actif sur cette machine : installe-le et connecte-toi,                      puis réessaie (le téléphone doit être sur le même réseau Tailscale)"
                )
            })?;
            let j = solo_core::appareil::jumeler(db, &a.nom).await?;
            crate::reseau::reveiller();
            // SECURITY: le jeton ne sort qu'ici, une fois, dans l'adresse du QR
            // code — et dans son fragment (`#`), qu'un navigateur n'envoie jamais
            // au serveur ni dans les journaux.
            ok(serde_json::json!({
                "appareil": j.appareil,
                "adresse": crate::reseau::adresse_jumelage(ip, &j.jeton),
            }))
        }
        "lister_appareils" => {
            let ip = crate::reseau::adresse_tailscale();
            ok(serde_json::json!({
                "appareils": solo_core::appareil::lister(db).await?,
                "tailscale": ip.map(|ip| ip.to_string()),
                "apk": crate::reseau::apk_disponible(ip),
            }))
        }
        // ---- La file des gestes proposés par un appareil ------------------
        //
        // Lister est ouvert aux appareils (le téléphone y voit ce qu'il a
        // proposé) ; confirmer et refuser sont réservés à la machine
        // (`RESERVEES_MACHINE`) : c'est devant elle qu'on décide.
        "lister_file_commandes" => ok(serde_json::json!({
            "commandes": solo_core::commande_attente::lister(db).await?,
            "a_confirmer": solo_core::commande_attente::a_confirmer(db).await?,
        })),
        "confirmer_commande" => {
            let a: Id = args(a)?;
            let c = solo_core::commande_attente::a_executer(db, a.id).await?;
            // SECURITY: la confirmation rejoue **exactement** la commande
            // proposée, avec les capacités de cette machine — et jamais une
            // commande de la file elle-même, ni une commande réservée.
            if RESERVEES_MACHINE.contains(&c.commande.as_str()) {
                let d = solo_core::commande_attente::decider(
                    db,
                    c.id,
                    solo_core::commande_attente::ECHOUEE,
                    "commande réservée à la machine : elle ne se propose pas",
                )
                .await?;
                return ok(d);
            }
            let arguments: Value = serde_json::from_str(&c.arguments).unwrap_or(Value::Null);
            let (statut, resultat) =
                match Box::pin(appeler(db, capacites, &c.commande, arguments)).await {
                    Ok(v) => (solo_core::commande_attente::EXECUTEE, resume(&v)),
                    Err(e) => (solo_core::commande_attente::ECHOUEE, e.to_string()),
                };
            ok(solo_core::commande_attente::decider(db, c.id, statut, &resultat).await?)
        }
        "refuser_commande" => {
            let a: Id = args(a)?;
            ok(solo_core::commande_attente::decider(
                db,
                a.id,
                solo_core::commande_attente::REFUSEE,
                "",
            )
            .await?)
        }

        // Ouvert aux appareils : le téléphone y apprend s'il existe une version
        // de l'app plus récente que la sienne. Rien de la machine n'y paraît.
        "app_mobile" => ok(crate::reseau::version_apk()),
        "revoquer_appareil" => {
            let a: Id = args(a)?;
            solo_core::appareil::revoquer(db, a.id).await?;
            crate::reseau::reveiller();
            ok(())
        }

        // ---- Disque : la deuxième issue, « déporter » -------------------------
        "parcourir_dossier" => {
            exige(capacites.disque, "parcourir le disque")?;
            #[derive(Deserialize)]
            struct A {
                chemin: Option<String>,
                #[serde(default)]
                dossiers_seulement: bool,
                #[serde(default)]
                extensions: Vec<String>,
            }
            let a: A = args(a)?;
            ok(crate::disque::parcourir(
                a.chemin.as_deref(),
                a.dossiers_seulement,
                &a.extensions,
            )?)
        }

        // ---- Runner : le propre du déploiement « machine » --------------------
        "executer_commande" => {
            exige(capacites.runner, "exécuter sur la machine")?;
            let a: CommandeCwd = args(a)?;
            ok(runner::executer(&a.commande, a.cwd.as_deref())?)
        }
        "lancer_commande" => {
            exige(capacites.runner, "exécuter sur la machine")?;
            let a: CommandeCwd = args(a)?;
            ok(runner::lancer_commande(&a.commande, a.cwd.as_deref())?)
        }
        // ---- Sessions de terminal : une commande dont on suit la sortie -------
        "demarrer_session" => {
            exige(capacites.runner, "exécuter sur la machine")?;
            #[derive(Deserialize)]
            struct A {
                titre: String,
                commande: String,
                cwd: Option<String>,
            }
            let a: A = args(a)?;
            ok(crate::runner::sessions::demarrer(&a.titre, &a.commande, a.cwd.as_deref())?)
        }
        "lister_sessions" => {
            exige(capacites.runner, "exécuter sur la machine")?;
            ok(crate::runner::sessions::lister())
        }
        "lire_session" => {
            exige(capacites.runner, "exécuter sur la machine")?;
            #[derive(Deserialize)]
            struct A {
                id: u64,
                #[serde(default)]
                depuis: u64,
            }
            let a: A = args(a)?;
            ok(crate::runner::sessions::lire(a.id, a.depuis)?)
        }
        "arreter_session" => {
            exige(capacites.runner, "exécuter sur la machine")?;
            #[derive(Deserialize)]
            struct A {
                id: u64,
            }
            let a: A = args(a)?;
            ok(crate::runner::sessions::arreter(a.id)?)
        }
        "fermer_session" => {
            exige(capacites.runner, "exécuter sur la machine")?;
            #[derive(Deserialize)]
            struct A {
                id: u64,
            }
            let a: A = args(a)?;
            ok(crate::runner::sessions::fermer(a.id)?)
        }
        "ouvrir_terminal" => {
            exige(capacites.runner, "exécuter sur la machine")?;
            let a: CommandeCwd = args(a)?;
            ok(runner::ouvrir_terminal(&a.commande, a.cwd.as_deref())?)
        }
        "lancer_app" => {
            exige(capacites.runner, "exécuter sur la machine")?;
            #[derive(Deserialize)]
            struct A {
                programme: String,
                args: Option<Vec<String>>,
                cwd: Option<String>,
            }
            let a: A = args(a)?;
            ok(runner::lancer_detache(
                &a.programme,
                &a.args.unwrap_or_default(),
                a.cwd.as_deref(),
            )?)
        }
        "ouvrir_chemin" => {
            exige(capacites.runner, "exécuter sur la machine")?;
            #[derive(Deserialize)]
            struct A {
                cible: String,
            }
            let a: A = args(a)?;
            ok(runner::ouvrir(&a.cible)?)
        }
        "creer_dossier" => {
            exige(capacites.runner, "exécuter sur la machine")?;
            let a: Chemin = args(a)?;
            ok(runner::creer_dossier(&a.chemin)?)
        }

        // ---- Coffre-fort ------------------------------------------------------
        // SECURITY: `obtenir_secret` renvoie une valeur déchiffrée. La route qui
        // mène ici exige le jeton à chaque requête (cf. `http.rs`, security.md 5),
        // et l'agent n'écoute que sur la boucle locale.
        "definir_secret" => {
            exige(capacites.coffre, "coffre-fort")?;
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                cle: String,
                libelle: Option<String>,
                valeur: String,
            }
            let a: A = args(a)?;
            ok(coffre::definir_secret(db, a.projet_id, &a.cle, a.libelle.as_deref(), &a.valeur).await?)
        }
        // La clé publique du sceau : elle ne permet que de sceller, un appareil
        // la lit pour chiffrer un secret avant de le mettre en file.
        "cle_sceau" => ok(sceau::cle_publique()?),
        // Un secret scellé par un appareil (`vault::sceau`) : proposable, parce
        // que la file ne garde qu'un chiffré que seule cette machine ouvre.
        // SECURITY: la valeur n'existe en clair qu'ici, en mémoire, le temps de
        // la rechiffrer avec la clé maître ; elle n'est ni loguée ni rendue.
        "definir_secret_scelle" => {
            exige(capacites.coffre, "coffre-fort")?;
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                cle: String,
                libelle: Option<String>,
                scelle: sceau::Scelle,
            }
            let a: A = args(a)?;
            let valeur = sceau::ouvrir(&a.scelle, &sceau::contexte(a.projet_id, &a.cle))?;
            coffre::definir_secret(db, a.projet_id, &a.cle, a.libelle.as_deref(), &valeur).await?;
            ok(format!("« {} » rangé au coffre", a.cle))
        }
        "obtenir_secret" => {
            exige(capacites.coffre, "coffre-fort")?;
            let a: ProjetCle = args(a)?;
            ok(coffre::obtenir_secret(db, a.projet_id, &a.cle).await?)
        }
        "lister_secrets" => {
            exige(capacites.coffre, "coffre-fort")?;
            let a: ProjetId = args(a)?;
            ok(coffre::lister_secrets(db, a.projet_id).await?)
        }
        // Garder une clé sur la machine, ou la rendre lisible au téléphone.
        "definir_portee_secret" => {
            exige(capacites.coffre, "coffre-fort")?;
            #[derive(Deserialize)]
            struct A {
                projet_id: i64,
                cle: String,
                machine_seulement: bool,
            }
            let a: A = args(a)?;
            ok(coffre::definir_machine_seulement(db, a.projet_id, &a.cle, a.machine_seulement).await?)
        }
        "supprimer_secret" => {
            exige(capacites.coffre, "coffre-fort")?;
            let a: ProjetCle = args(a)?;
            ok(coffre::supprimer_secret(db, a.projet_id, &a.cle).await?)
        }

        inconnue => Err(anyhow::anyhow!("commande inconnue : {inconnue}").into()),
    }
}

/// Relit un moment de présentation. Absent ou illisible vaut « coup d'œil » :
/// c'est le moment par défaut, celui d'un écran qu'on balaie.
fn moment_de(code: Option<&str>) -> solo_core::vue::Moment {
    code.and_then(solo_core::vue::Moment::depuis_code)
        .unwrap_or_default()
}

/// Noms de commandes servis par l'agent — sert de garde de parité avec le front.
/// Les commandes qu'un **appareil jumelé** ne peut pas appeler, quel que soit
/// son profil : gérer les appareils, c'est décider qui entre.
pub const RESERVEES_MACHINE: &[&str] = &[
    "jumeler_appareil",
    "lister_appareils",
    "revoquer_appareil",
    // Décider d'un geste proposé se fait devant la machine.
    "confirmer_commande",
    "refuser_commande",
];

/// La capacité qu'exige chaque commande qui en exige une — les `exige(…)` de
/// [`appeler`], recensés (un test vérifie que la liste et le code concordent).
///
/// Sert à la porte réseau : un geste refusé à un appareil faute de `runner` ou
/// de `disque` peut être **proposé** à la machine ; faute de `coffre`, jamais —
/// son résultat est un secret, qui devrait voyager jusqu'au téléphone.
pub const CAPACITE_REQUISE: &[(&str, &str)] = &[
    ("supprimer_projet", "disque"),
    ("ecrire_fiche", "disque"),
    ("synchroniser_notes", "disque"),
    ("trancher_note", "disque"),
    ("supprimer_note", "disque"),
    ("ajouter_acces", "disque"),
    ("lancer_build", "runner"),
    ("ajouter_script", "disque"),
    ("scanner_repertoire", "disque"),
    ("generer_squelette_projet", "disque"),
    ("comparer_gabarits_projet", "disque"),
    ("maj_gabarits_projet", "disque"),
    ("parcourir_dossier", "disque"),
    ("executer_commande", "runner"),
    ("lancer_commande", "runner"),
    ("demarrer_session", "runner"),
    ("lister_sessions", "runner"),
    ("lire_session", "runner"),
    ("arreter_session", "runner"),
    ("fermer_session", "runner"),
    ("ouvrir_terminal", "runner"),
    ("lancer_app", "runner"),
    ("ouvrir_chemin", "runner"),
    ("creer_dossier", "runner"),
    ("definir_secret", "coffre"),
    ("definir_secret_scelle", "coffre"),
    ("obtenir_secret", "coffre"),
    ("lister_secrets", "coffre"),
    ("definir_portee_secret", "coffre"),
    ("supprimer_secret", "coffre"),
];

/// Les commandes du coffre qu'un appareil peut proposer : leurs arguments ne
/// portent qu'un **sceau**, que seule cette machine ouvre (`vault::sceau`).
/// Rien en clair n'entre en file, et rien ne revient vers l'appareil.
pub const SCELLEES: &[&str] = &["definir_secret_scelle"];

/// La capacité qui manque à un appareil pour cette commande, si elle peut être
/// proposée à la machine (`runner`, `disque`, ou le coffre **scellé**). `None` :
/// elle ne s'exige rien, ou elle touche au coffre en clair.
pub fn proposable(commande: &str) -> Option<&'static str> {
    CAPACITE_REQUISE
        .iter()
        .find(|(c, _)| *c == commande)
        .map(|(_, cap)| *cap)
        .filter(|cap| *cap != "coffre" || SCELLEES.contains(&commande))
}

/// Le résultat d'une commande confirmée, tel qu'on le garde : lisible, borné.
fn resume(v: &Value) -> String {
    let texte = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        autre => autre.to_string(),
    };
    texte.chars().take(4000).collect()
}

pub const COMMANDES: &[&str] = &[
    "capacites",
    "jumeler_appareil",
    "lister_appareils",
    "revoquer_appareil",
    "app_mobile",
    "lister_file_commandes",
    "confirmer_commande",
    "refuser_commande",
    "lister_anomalies",
    "compter_anomalies",
    "lister_alias",
    "resoudre_alias",
    "amorcer_socle",
    "charger_socle_projet",
    "declarer_concept",
    "lister_concepts",
    "retirer_concept",
    "declarer_recette",
    "lister_recettes",
    "lister_verbes",
    "retirer_recette",
    "etat_recette",
    "declarer_fournisseur",
    "lister_fournisseurs",
    "retirer_fournisseur",
    "plan_recette",
    "lister_sollicitations",
    "poser_sollicitation",
    "preparer_recette",
    "repondre_sollicitation",
    "refuser_sollicitation",
    "rouvrir_sollicitation",
    "instruction_recette",
    "ranger_reponse",
    "executer_recette",
    "auditer_declarations",
    "lister_observations",
    "lister_mesures",
    "voies_corrigees",
    "budget_sollicitations",
    "emettre_sollicitations",
    "sollicitations_en_attente",
    "perimetre_synchronisation",
    "extraire_pour_synchronisation",
    "recit_journal",
    "identite_magasin",
    "horloge_locale",
    "comparer_horloge",
    "poser_divergence",
    "trancher_divergence",
    "divergences_en_attente",
    "s_abonner_journal",
    "nouveautes_journal",
    "accuser_journal",
    "abonnes_journal",
    "reagir_au_journal",
    "reactions_en_attente",
    "clore_reaction",
    "confier_fichier",
    "lister_assets",
    "assets_seulement_locaux",
    "recuperer_asset",
    "pousser_asset",
    "etat_quota_assets",
    "instruction_elagage",
    "proposer_elagage",
    "lister_elagages",
    "valider_elagage",
    "executer_ou_deporter",
    "declarer_agent",
    "lister_agents",
    "file_deport",
    "deports_a_annoncer",
    "annoncer_deport",
    "terminer_deport",
    "executer_composition",
    "echelle_recette",
    "executions_incompletes",
    "historique_executions",
    "analyser_impact",
    "declarer_declencheur",
    "lister_declencheurs",
    "retirer_declencheur",
    "evaluer_declencheurs",
    "declarer_validite",
    "lister_validites",
    "retirer_validite",
    "lister_perimes",
    "etat_ingredient",
    "etats_recette",
    "etats_projet",
    "demander_contexte",
    "declarer_canal",
    "lister_canaux",
    "retirer_canal",
    "destinataires",
    "noter_valeur",
    "oublier_valeur",
    "lister_memoire",
    "lister_registre",
    "definir_entree_registre",
    "desactiver_entree_registre",
    "parcourir_dossier",
    "lister_projets",
    "lister_projets_avec_tags",
    "obtenir_projet",
    "creer_projet",
    "modifier_projet",
    "assigner_tag",
    "retirer_tag",
    "lister_dossiers",
    "creer_dossier_projet",
    "renommer_dossier",
    "supprimer_dossier",
    "ajouter_projet_dossier",
    "retirer_projet_dossier",
    "definir_dossiers_projet",
    "definir_icone_projet",
    "retirer_icone_projet",
    "ajouter_media",
    "lister_media",
    "supprimer_media",
    "lister_connaissance",
    "personas_projet",
    "ingerer_connaissance",
    "ingerer_projet_connaissance",
    "ingerer_categorie_connaissance",
    "versions_fiche",
    "lister_notes",
    "ecrire_fiche",
    "obtenir_note",
    "enregistrer_note",
    "synchroniser_notes",
    "trancher_note",
    "supprimer_note",
    "ajouter_acces",
    "ouvrir_relais",
    "lien_build",
    "lancer_build",
    "ajouter_script",
    "analyser_connaissance",
    "cibles_mentions",
    "ingerer_element",
    "saisir_connaissance",
    "importer_tableur",
    "ingerer_composite",
    "resoudre_relations",
    "auditer_base",
    "scanner_repertoire",
    "importer_projets",
    "generer_squelette_projet",
    "etat_squelette_projet",
    "comparer_gabarits_projet",
    "maj_gabarits_projet",
    "executer_commande",
    "lancer_commande",
    "demarrer_session",
    "lister_sessions",
    "lire_session",
    "arreter_session",
    "fermer_session",
    "ouvrir_terminal",
    "lancer_app",
    "ouvrir_chemin",
    "creer_dossier",
    "definir_secret",
    "cle_sceau",
    "definir_secret_scelle",
    "obtenir_secret",
    "lister_secrets",
    "definir_portee_secret",
    "supprimer_secret",
    // Couche de présentation (`intrafassage`)
    "amorcer_socle_presentation",
    "squelette_projet",
    "carte_projet",
    "distances_projet",
    "catalogue_modules",
    "clore_invitation",
    "noter_usage",
    "motifs_projet",
    "proposer_organisation",
    "decider_organisation",
    "historique_organisation",
    "lister_groupes",
    "lister_sujets",
    "contexte_local_page",
    "pages_du_module",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalise_les_cles_camel_du_front() {
        let entree = serde_json::json!({ "projetId": 3, "dossierIds": [1, 2] });
        let sortie = normaliser(entree);
        assert_eq!(sortie["projet_id"], 3);
        assert_eq!(sortie["dossier_ids"][1], 2);
    }

    /// Chaque `exige(capacites.X, …)` du code est recensé dans
    /// `CAPACITE_REQUISE`, avec la même capacité — sinon la porte réseau
    /// proposerait à la machine ce qu'il fallait refuser, ou l'inverse.
    #[test]
    fn la_liste_des_capacites_requises_suit_le_code() {
        let source = include_str!("ipc.rs");
        let mut trouves = Vec::new();
        let mut commande: Option<String> = None;
        for ligne in source.lines() {
            let l = ligne.trim();
            if let Some(reste) = l.strip_prefix('"') {
                if let Some((nom, suite)) = reste.split_once('"') {
                    if suite.trim_start().starts_with("=>") {
                        commande = Some(nom.to_string());
                    }
                }
            }
            if let Some(reste) = l.strip_prefix("exige(capacites.") {
                let cap = reste.split(',').next().unwrap_or_default().to_string();
                trouves.push((commande.clone().expect("exige hors d'une commande"), cap));
            }
        }
        let attendus: Vec<(String, String)> = CAPACITE_REQUISE
            .iter()
            .map(|(c, cap)| (c.to_string(), cap.to_string()))
            .collect();
        assert_eq!(trouves, attendus);
    }

    #[test]
    fn le_coffre_ne_se_propose_jamais() {
        assert_eq!(proposable("executer_commande"), Some("runner"));
        assert_eq!(proposable("maj_gabarits_projet"), Some("disque"));
        assert_eq!(proposable("obtenir_secret"), None);
        assert_eq!(proposable("definir_secret"), None);
        assert_eq!(proposable("definir_secret_scelle"), Some("coffre"), "un sceau peut attendre en file");
        assert_eq!(proposable("lister_projets"), None);
    }

    #[test]
    fn ne_touche_pas_aux_structs_imbriquees() {
        // `nouveau` est désérialisé par serde avec ses propres noms de champs :
        // normaliser au-delà du premier niveau les casserait.
        let entree = serde_json::json!({ "nouveau": { "type_projet": "tauri" } });
        let sortie = normaliser(entree);
        assert_eq!(sortie["nouveau"]["type_projet"], "tauri");
    }
}
