//! Faire atterrir un fichier confié — tâche d'idéation `archi-fichier-depot`.
//!
//! Le cœur décrit (`solo_core::asset`) ; **ici** on touche le disque et le
//! dépôt, parce que les deux sont situés (S37).
//!
//! ## Trois moments, et ils ne se confondent pas
//!
//! 1. **atterrir** — le fichier est copié à l'emplacement prévu par le contrat
//!    (`.solo/assets/`) et sa référence est enregistrée. Le projet en devient
//!    propriétaire ;
//! 2. **être prêt** — si le projet a un dépôt, le fichier y est *ajouté à
//!    l'index*. Sinon, l'asset reste `local` **et le dit** : un fichier qu'on
//!    croit sauvegardé et qui ne l'est pas est pire qu'un fichier qu'on sait
//!    seul sur une machine ;
//! 3. **être poussé** — [`pousser`] exige une **confirmation explicite**.
//!
//! Le troisième point mérite d'être justifié, parce que l'idéation dit
//! simplement « et le pousser vers son dépôt ». Pousser est une action
//! **tournée vers l'extérieur** : ce qui part est public pour tous ceux qui ont
//! accès au dépôt, et ne se reprend pas vraiment. `security.md` §6 et la
//! discipline de S26 (« l'irréversible se confirme ») s'appliquent donc, et
//! `pousser` sans confirmation **rend la liste de ce qui serait fait**.
//!
//! ## L'appareil qui n'a pas de disque
//!
//! « Un envoi depuis un appareil sans dépôt passe par l'agent qui possède le
//! projet. » C'est exactement la troisième issue de S48 : sans la capacité
//! `disque`, l'atterrissage est **déporté** vers un agent capable, au lieu
//! d'échouer.

use serde::Serialize;

use solo_core::asset::{self, Asset, NouvelAsset};
use solo_core::db::Db;
use solo_core::error::AppResult;

use crate::capacites::Capacites;
use crate::runner::service as runner;

/// Ce qu'un dépôt de fichier a donné.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "kebab-case", tag = "issue")]
pub enum Confie {
    /// Atterri ici, référence enregistrée.
    Atterri {
        asset: Asset,
        /// Le projet a-t-il un dépôt git ?
        depot_present: bool,
    },
    /// Cet appareil n'a pas de disque : l'envoi passe par un agent qui l'a (S48).
    Deportee(solo_core::deport::ActionDeportee),
    /// Aucun agent connu ne sait le faire.
    Masquee { parce_que: String },
}

/// Empreinte de contenu — FNV-1a 64 bits, écrite en hexadécimal.
///
/// Ni cryptographique, ni destinée à l'être : elle sert à **constater qu'un
/// fichier a changé**, pas à prouver qu'il n'a pas été altéré. Une somme forte
/// aurait demandé une dépendance de plus pour répondre à une question qu'on ne
/// pose pas.
fn empreinte(octets: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for o in octets {
        h ^= *o as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Le projet a-t-il un dépôt git ?
fn depot_present(racine: &std::path::Path) -> bool {
    racine.join(".git").exists()
}

/// **Fait atterrir un fichier confié** dans les ressources du projet.
///
/// Copie à l'emplacement contractuel, enregistre la **référence** (jamais les
/// octets), et ajoute à l'index si un dépôt existe.
pub async fn confier(
    db: &Db,
    capacites: &Capacites,
    projet_id: i64,
    chemin_source: &str,
    nom: Option<&str>,
    // Le lot où le ranger : quarante maquettes rangées ensemble comptent pour
    // **une** entrée du quota de rangement (S54).
    dossier: Option<&str>,
) -> AppResult<Confie> {
    // Sans disque, on ne fait pas atterrir : on déporte (S48).
    if !capacites.disque {
        return match solo_core::deport::issue(db, false, solo_core::verbe::DISQUE).await? {
            solo_core::deport::Issue::Masquer { parce_que } => Ok(Confie::Masquee { parce_que }),
            issue => Ok(Confie::Deportee(
                solo_core::deport::deposer(
                    db,
                    projet_id,
                    "confier-fichier",
                    solo_core::verbe::DISQUE,
                    &issue,
                )
                .await?,
            )),
        };
    }

    let projet = solo_core::projects::service::obtenir_projet(db, projet_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("projet inconnu : {projet_id}"))?;
    let racine = std::path::Path::new(&projet.chemin);

    let source = std::path::Path::new(chemin_source);
    let octets = std::fs::read(source).map_err(|e| {
        anyhow::anyhow!("fichier confié illisible ({chemin_source}) : {e}")
    })?;

    let nom = nom
        .map(str::to_string)
        .or_else(|| source.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_else(|| "sans-nom".to_string());
    let chemin_relatif = asset::emplacement_dans(dossier, &nom);
    let destination = racine.join(&chemin_relatif);
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent).map_err(anyhow::Error::from)?;
    }
    std::fs::write(&destination, &octets).map_err(anyhow::Error::from)?;

    let asset = asset::confier(
        db,
        projet_id,
        &NouvelAsset {
            nom,
            type_mime: type_devine(&destination),
            taille: octets.len() as i64,
            empreinte: empreinte(&octets),
            source: solo_core::provenance::FICHIER.to_string(),
            dossier: dossier.map(str::to_string),
        },
    )
    .await?;

    // Le dépôt devient la référence en ligne — mais seulement une fois poussé,
    // et pousser se confirme. Ici, on prépare et on **dit où on en est**.
    let present = depot_present(racine);
    let parce_que = if present {
        // Ajouter à l'index n'envoie rien : c'est local et ça se défait.
        let _ = runner::executer(
            &format!("git add \"{chemin_relatif}\""),
            Some(&projet.chemin),
        );
        format!(
            "atterri dans « {chemin_relatif} » et ajouté à l'index. Il devient la référence \
             en ligne une fois poussé — ce qui se confirme."
        )
    } else {
        format!(
            "atterri dans « {chemin_relatif} ». Ce projet **n'a pas de dépôt** : le fichier \
             n'existe que sur cette machine, et rien ne le sauvegardera à votre place."
        )
    };
    let asset = asset::noter_etat(db, asset.id, asset::LOCAL, &parce_que).await?;

    Ok(Confie::Atterri {
        asset,
        depot_present: present,
    })
}

/// Type deviné d'après l'extension. Grossier et assumé : la connaissance ne
/// contient pas le fichier, donc rien ne dépend de ce champ pour être correct.
fn type_devine(chemin: &std::path::Path) -> String {
    match chemin
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "md" => "text/markdown",
        "txt" => "text/plain",
        "json" => "application/json",
        "" => "application/octet-stream",
        _ => "application/octet-stream",
    }
    .to_string()
}

// ── Élaguer, après validation seulement (`archi-extraction-utile`) ──────────

/// Ce qu'une validation d'élagage a réellement fait.
#[derive(Debug, Clone, Serialize)]
pub struct Elague {
    pub elagage: solo_core::elagage::Elagage,
    /// Les fichiers **effectivement** effacés du disque.
    pub fichiers_retires: Vec<String>,
    pub parce_que: String,
}

/// **Applique une proposition d'élagage** — et c'est le seul endroit où un
/// fichier confié disparaît.
///
/// Le cœur retire les références (il ne touche pas au disque, S37) ; ici, on
/// efface ce que **cette validation-là** a nommé, et rien d'autre. Un asset n'a
/// pas d'historique (S50) : ce qui part ne revient pas.
pub async fn appliquer_elagage(
    db: &Db,
    projet_id: i64,
    elagage_id: i64,
    garder_tout: bool,
) -> AppResult<Elague> {
    let projet = solo_core::projects::service::obtenir_projet(db, projet_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("projet inconnu : {projet_id}"))?;
    let racine = std::path::Path::new(&projet.chemin);

    let elagage = solo_core::elagage::valider(db, elagage_id, garder_tout).await?;
    if !elagage.validee() {
        return Ok(Elague {
            parce_que: "rien n'a été retiré : la proposition a été refusée, et tous les \
                        fichiers sont restés en place."
                .to_string(),
            elagage,
            fichiers_retires: Vec::new(),
        });
    }

    let mut retires = Vec::new();
    for chemin in elagage.retires() {
        let cible = racine.join(&chemin);
        if cible.exists() && std::fs::remove_file(&cible).is_ok() {
            retires.push(chemin);
        }
    }
    let parce_que = format!(
        "{} fichier(s) retiré(s) après validation. Un asset n'a pas d'historique : ce qui \
         part ne revient pas.",
        retires.len()
    );
    Ok(Elague {
        elagage,
        fichiers_retires: retires,
        parce_que,
    })
}

// ── Récupérer un fichier absent (`archi-fichier-demande`) ───────────────────

/// Ce qu'une tentative de récupération a donné.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "kebab-case", tag = "issue")]
pub enum Recuperation {
    /// Les octets étaient déjà là.
    DejaLa { asset: Asset },
    /// Repris du dépôt, qui en est la référence en ligne (S50).
    Reprise { asset: Asset, depuis: String },
    /// Un agent peut l'avoir : la demande part en file (S48).
    Deportee {
        asset: Asset,
        action: solo_core::deport::ActionDeportee,
    },
    /// Personne ne sait le rendre : il faut le redemander — ou renoncer.
    /// **L'asset reste entièrement descriptible.**
    ADemander {
        asset: Asset,
        etat: asset::EtatAsset,
        solutions: Vec<asset::Solution>,
    },
}

/// Le fichier est-il physiquement là ? Question **située**, donc posée ici.
fn present(racine: &std::path::Path, chemin: &str) -> bool {
    racine.join(chemin).exists()
}

/// **Récupère un fichier confié absent**, en suivant les solutions déclarées
/// dans leur ordre.
///
/// Aucune voie n'est promise : celle du dépôt est **tentée**, et si le fichier
/// n'est pas là après, on passe à la suivante. Rendre « repris » sans vérifier
/// serait exactement le genre de promesse que S48 refuse de faire.
pub async fn recuperer(
    db: &Db,
    projet_id: i64,
    asset_id: i64,
    moment: solo_core::fournisseur::Moment,
) -> AppResult<Recuperation> {
    let projet = solo_core::projects::service::obtenir_projet(db, projet_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("projet inconnu : {projet_id}"))?;
    let racine = std::path::Path::new(&projet.chemin);
    let asset = asset::lister(db, projet_id)
        .await?
        .into_iter()
        .find(|a| a.id == asset_id)
        .ok_or_else(|| anyhow::anyhow!("fichier confié inconnu : {asset_id}"))?;

    if present(racine, &asset.chemin) {
        return Ok(Recuperation::DejaLa { asset });
    }

    let solutions = asset::solutions(db, &asset, moment).await?;
    for solution in &solutions {
        match (solution.genre.as_str(), solution.cible.as_deref()) {
            ("magasin", Some("depot")) => {
                // Tentée, pas promise : on vérifie après.
                let _ = runner::executer(
                    &format!("git checkout -- \"{}\"", asset.chemin),
                    Some(&projet.chemin),
                );
                if present(racine, &asset.chemin) {
                    return Ok(Recuperation::Reprise {
                        asset,
                        depuis: "depot".into(),
                    });
                }
            }
            ("magasin", Some(agent)) => {
                let issue = solo_core::deport::issue(db, false, solo_core::verbe::DISQUE).await?;
                if let solo_core::deport::Issue::Deporter { .. } = issue {
                    let action = solo_core::deport::deposer(
                        db,
                        projet_id,
                        &format!("recuperer-fichier:{}", asset.nom),
                        solo_core::verbe::DISQUE,
                        &issue,
                    )
                    .await?;
                    let _ = agent;
                    return Ok(Recuperation::Deportee { asset, action });
                }
            }
            _ => {}
        }
    }

    // Rien n'a marché — et l'asset n'a rien perdu de ce qu'on en savait.
    Ok(Recuperation::ADemander {
        etat: asset::etat(false, &solutions),
        asset,
        solutions,
    })
}

/// Ce que pousser ferait, ou a fait.
#[derive(Debug, Clone, Serialize)]
pub struct Poussee {
    pub asset: Asset,
    /// Faux = rien n'a été envoyé, et voici ce qui le serait.
    pub fait: bool,
    pub commandes: Vec<String>,
    pub parce_que: String,
}

/// **Pousse un asset vers le dépôt** — après confirmation explicite.
///
/// Sans `confirme`, rend la liste de ce qui serait fait **et ne fait rien** :
/// même forme que S26, pour la même raison. Pousser est tourné vers l'extérieur,
/// et ce qui est parti ne se reprend pas vraiment (`security.md` §6).
pub async fn pousser(
    db: &Db,
    projet_id: i64,
    asset_id: i64,
    confirme: bool,
) -> AppResult<Poussee> {
    let projet = solo_core::projects::service::obtenir_projet(db, projet_id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("projet inconnu : {projet_id}"))?;
    let assets = asset::lister(db, projet_id).await?;
    let asset = assets
        .into_iter()
        .find(|a| a.id == asset_id)
        .ok_or_else(|| anyhow::anyhow!("fichier confié inconnu : {asset_id}"))?;

    let commandes = vec![
        format!("git add \"{}\"", asset.chemin),
        format!("git commit -m \"assets: {}\"", asset.nom),
        "git push".to_string(),
    ];

    if !depot_present(std::path::Path::new(&projet.chemin)) {
        return Ok(Poussee {
            parce_que: format!(
                "« {} » n'a pas de dépôt : il n'y a nulle part où pousser. Le fichier reste \
                 local, et c'est un fait, pas un échec.",
                projet.nom
            ),
            asset,
            fait: false,
            commandes: Vec::new(),
        });
    }

    if !confirme {
        return Ok(Poussee {
            asset,
            fait: false,
            parce_que: "pousser envoie le fichier là où d'autres le verront, et ce qui est \
                        parti ne se reprend pas vraiment. Confirme pour l'envoyer."
                .to_string(),
            commandes,
        });
    }

    for commande in &commandes {
        runner::executer(commande, Some(&projet.chemin))?;
    }
    let asset = asset::noter_etat(
        db,
        asset.id,
        asset::AU_DEPOT,
        "poussé : le dépôt en est désormais la référence en ligne.",
    )
    .await?;
    Ok(Poussee {
        asset,
        fait: true,
        commandes,
        parce_que: "le dépôt en est désormais la référence en ligne.".to_string(),
    })
}
