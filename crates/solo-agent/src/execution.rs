//! **Dérouler une recette** — le dernier maillon de la couche décision.
//!
//! Le cœur déclare, compare, route, demande et rend la main. Il n'exécute pas :
//! lancer un processus est un accès à la machine, et le cœur doit rester
//! compilable pour un navigateur. L'exécution vit donc **ici**, dans l'agent,
//! avec le runner.
//!
//! ## Ce qui est vérifié avant de faire quoi que ce soit
//!
//! Dans cet ordre, et rien n'est lancé tant que les quatre ne sont pas vrais :
//!
//! 1. **la recette est prête** — aucun ingrédient requis ne manque. On ne
//!    déroule pas une moitié d'enchaînement en espérant que la suite arrive ;
//! 2. **ce déploiement en est capable** — chaque verbe déclare la capacité qu'il
//!    exige, l'annonce de `capacites` tranche (S4/S18). En ligne, rien de tout
//!    cela ne tourne ;
//! 3. **les arguments se résolvent** — un argument nomme un concept, dont la
//!    valeur est lue en mémoire. Une valeur manquante arrête tout ;
//! 4. **l'irréversible est confirmé** — `security.md` §6. Sans confirmation, on
//!    **rend la liste de ce qui serait fait**, et on ne fait rien.
//!
//! ## Le produit revient en mémoire
//!
//! Une recette produit un concept ; à la fin, sa valeur est écrite avec l'origine
//! `recette`. C'est ce qui ferme la boucle : le produit devient un ingrédient
//! présent pour les recettes suivantes, indiscernable d'une réponse ou d'un
//! calcul — et il ne sera pas repayé.
//!
//! ## Ce qui est compté, et ce qui ne l'est pas (`archi-mesure-fiabilite`)
//!
//! **L'horloge est ici**, pas dans le cœur (S37) : l'agent chronomètre et
//! apporte la durée, `solo_core::mesure` en tire les conclusions.
//!
//! Une exécution n'est comptée que si elle a **commencé** — c'est-à-dire une
//! fois les quatre vérifications passées. Une recette refusée parce qu'il lui
//! manque un ingrédient, parce que le déploiement n'en est pas capable, ou parce
//! qu'une confirmation manque, **n'est pas un échec de la recette** : compter
//! ces refus ferait baisser la fiabilité de ce qui marche très bien dès qu'on
//! l'appelle mal. Une opération partie en file n'est pas comptée non plus : rien
//! n'a encore tourné.

use serde::{Deserialize, Serialize};

use solo_core::db::Db;
use solo_core::error::AppResult;

use crate::capacites::Capacites;
use crate::runner::service as runner;

/// Origine notée en mémoire pour un produit obtenu en déroulant une recette.
pub const ORIGINE: &str = "recette";

/// Ce qu'une étape a donné.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct EtapeExecutee {
    pub verbe: String,
    /// Ce qui a réellement été fait, arguments résolus — lisible tel quel.
    pub detail: String,
    /// Sortie de l'étape, quand elle en produit une.
    pub sortie: Option<String>,
}

/// Ce qu'une exécution a produit.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Rapport {
    pub recette: String,
    pub produit: String,
    /// Étapes réellement déroulées.
    pub etapes: Vec<EtapeExecutee>,
    /// Verbes irréversibles rencontrés. Non vide **et** rien d'exécuté = il
    /// manquait la confirmation.
    pub a_confirmer: Vec<String>,
    /// La valeur écrite en mémoire sous le produit, s'il y en a une.
    pub produit_ecrit: Option<String>,
    /// Le régime décidé **avant** d'exécuter, d'après la classe déclarée de la
    /// recette (`archi-classe-operation`). `File` **et** `etapes` vide = rien
    /// n'a été fait : cette opération ne doit pas bloquer l'écran.
    pub regime: solo_core::operation::Regime,
}

/// Arguments d'une exécution.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Demande {
    pub projet_id: i64,
    pub code: String,
    /// Confirmation explicite des verbes irréversibles. Faux par défaut : on ne
    /// suppose jamais qu'une action destructive est autorisée.
    #[serde(default)]
    pub confirme: bool,
}

/// Résout un argument : le texte nomme un **concept**, dont la valeur est lue en
/// mémoire.
///
/// Une valeur absente arrête l'exécution au lieu de passer le nom du concept tel
/// quel à un shell — ce qui aurait lancé `git status` dans un dossier appelé
/// « chemin-projet ».
async fn resoudre(db: &Db, projet_id: i64, concept: &str) -> AppResult<String> {
    let valeur = solo_core::memoire::lire(db, projet_id, concept).await?;
    let valeur = valeur.ok_or_else(|| {
        anyhow::anyhow!(
            "l'étape a besoin de « {concept} », dont la valeur n'est pas connue. \
             Prépare la recette : ce qui manque sera demandé."
        )
    })?;
    // Les valeurs sont du JSON : une chaîne est déballée, le reste passe tel quel.
    Ok(match serde_json::from_str::<serde_json::Value>(&valeur) {
        Ok(serde_json::Value::String(s)) => s,
        _ => valeur,
    })
}

/// Lit un argument nommé de l'étape, puis le résout.
async fn argument(
    db: &Db,
    projet_id: i64,
    arguments: &serde_json::Value,
    nom: &str,
) -> AppResult<Option<String>> {
    let Some(concept) = arguments.get(nom).and_then(|v| v.as_str()) else {
        return Ok(None);
    };
    Ok(Some(resoudre(db, projet_id, concept).await?))
}

/// **Déroule une recette.** Rien n'est lancé si l'une des quatre vérifications
/// échoue ; en particulier, sans confirmation, la liste de ce qui serait fait
/// est rendue **sans que rien ne soit fait**.
pub async fn executer(db: &Db, capacites: &Capacites, demande: &Demande) -> AppResult<Rapport> {
    let complete = solo_core::recette::obtenir(db, &demande.code)
        .await?
        .ok_or_else(|| anyhow::anyhow!("recette inconnue : « {} »", demande.code))?;

    // 1. Prête ?
    let etat = solo_core::recette::etat(db, demande.projet_id, &demande.code).await?;
    if !etat.prete {
        return Err(anyhow::anyhow!(
            "« {} » n'est pas prête : il manque {}. Prépare-la d'abord — ce qui manque \
             sera demandé ou calculé.",
            demande.code,
            etat.manquants.join(", ")
        )
        .into());
    }
    if complete.etapes.is_empty() {
        return Err(anyhow::anyhow!(
            "« {} » ne déclare aucun enchaînement : il n'y a rien à dérouler.",
            demande.code
        )
        .into());
    }

    // 2. Ce déploiement en est-il capable ? On vérifie **toutes** les étapes
    // avant la première : s'arrêter au milieu laisserait un état à moitié fait.
    for etape in &complete.etapes {
        let verbe = solo_core::verbe::obtenir(&etape.verbe)
            .ok_or_else(|| anyhow::anyhow!("verbe inconnu : « {} »", etape.verbe))?;
        if !capacites.couvre(verbe.capacite) {
            return Err(anyhow::anyhow!(
                "« {} » exige la capacité « {} », dont ce déploiement ne dispose pas.",
                verbe.code,
                verbe.capacite.unwrap_or("aucune")
            )
            .into());
        }
    }

    // 3 bis. Le **régime**, décidé sur la déclaration et sans rien exécuter :
    // une opération déclarée longue ne bloque pas l'écran en attendant de
    // s'avérer longue, elle part en file parce qu'elle est déclarée ainsi.
    let regime = solo_core::operation::regime(&complete.recette.classe);
    if regime == solo_core::operation::Regime::File {
        return Ok(Rapport {
            recette: complete.recette.code.clone(),
            produit: complete.recette.produit.clone(),
            etapes: Vec::new(),
            a_confirmer: Vec::new(),
            produit_ecrit: None,
            regime,
        });
    }

    // 4. L'irréversible se confirme (`security.md` §6). Avant toute chose : la
    // liste de ce qui serait fait vaut mieux qu'une action déjà commencée.
    let a_confirmer: Vec<String> = complete
        .etapes
        .iter()
        .filter_map(|e| solo_core::verbe::obtenir(&e.verbe))
        .filter(|v| v.irreversible)
        .map(|v| v.code.to_string())
        .collect();
    if !a_confirmer.is_empty() && !demande.confirme {
        return Ok(Rapport {
            recette: complete.recette.code.clone(),
            produit: complete.recette.produit.clone(),
            etapes: Vec::new(),
            a_confirmer,
            produit_ecrit: None,
            regime,
        });
    }

    // ── À partir d'ici, l'exécution a commencé : elle se mesure. ────────────
    let debut = std::time::Instant::now();
    let resultat = derouler(db, &complete, demande, regime).await;
    let duree_ms = i64::try_from(debut.elapsed().as_millis()).unwrap_or(i64::MAX);

    let issue = if resultat.is_ok() {
        solo_core::mesure::Issue::Abouti
    } else {
        solo_core::mesure::Issue::Echoue
    };
    // Une écriture de compteur ne doit jamais masquer ce qui vient de se passer :
    // si l'exécution a échoué, c'est son erreur qu'on rend, pas celle du
    // compteur.
    let compte = solo_core::mesure::enregistrer(
        db,
        solo_core::mesure::RECETTE,
        &complete.recette.code,
        issue,
        duree_ms,
    )
    .await;
    match (resultat, compte) {
        (Ok(rapport), Ok(_)) => Ok(rapport),
        (Ok(_), Err(e)) => Err(e),
        (Err(e), _) => Err(e),
    }
}

/// Le déroulement proprement dit, isolé pour que **ce qui est mesuré** soit
/// exactement ce qui s'exécute — ni les vérifications d'avant, ni l'écriture du
/// compteur d'après.
async fn derouler(
    db: &Db,
    complete: &solo_core::recette::RecetteComplete,
    demande: &Demande,
    regime: solo_core::operation::Regime,
) -> AppResult<Rapport> {
    // 3 + exécution : les arguments se résolvent au fil de l'eau, et la première
    // valeur manquante arrête tout.
    let mut executees = Vec::new();
    let mut derniere_sortie: Option<String> = None;
    for etape in &complete.etapes {
        let args = &etape.arguments;
        let (detail, sortie) = match etape.verbe.as_str() {
            "lancer-commande" => {
                let commande = argument(db, demande.projet_id, args, "commande")
                    .await?
                    .ok_or_else(|| anyhow::anyhow!("« lancer-commande » attend « commande »"))?;
                let cwd = argument(db, demande.projet_id, args, "cwd").await?;
                let r = runner::executer(&commande, cwd.as_deref())?;
                (
                    format!("{commande}{}", cwd.map(|c| format!(" (dans {c})")).unwrap_or_default()),
                    Some(if r.stdout.trim().is_empty() {
                        r.stderr.trim().to_string()
                    } else {
                        r.stdout.trim().to_string()
                    }),
                )
            }
            "lancer-detache" => {
                let commande = argument(db, demande.projet_id, args, "commande")
                    .await?
                    .ok_or_else(|| anyhow::anyhow!("« lancer-detache » attend « commande »"))?;
                let cwd = argument(db, demande.projet_id, args, "cwd").await?;
                runner::lancer_commande(&commande, cwd.as_deref())?;
                (commande, None)
            }
            "ouvrir-chemin" => {
                let cible = argument(db, demande.projet_id, args, "cible")
                    .await?
                    .ok_or_else(|| anyhow::anyhow!("« ouvrir-chemin » attend « cible »"))?;
                runner::ouvrir(&cible)?;
                (cible, None)
            }
            "creer-dossier" => {
                let chemin = argument(db, demande.projet_id, args, "chemin")
                    .await?
                    .ok_or_else(|| anyhow::anyhow!("« creer-dossier » attend « chemin »"))?;
                runner::creer_dossier(&chemin)?;
                (chemin, None)
            }
            "noter-valeur" => {
                let concept = args
                    .get("concept")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| anyhow::anyhow!("« noter-valeur » attend « concept »"))?;
                let valeur = args
                    .get("valeur")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| anyhow::anyhow!("« noter-valeur » attend « valeur »"))?;
                solo_core::memoire::noter(db, demande.projet_id, concept, valeur, ORIGINE).await?;
                (format!("{concept} = {valeur}"), None)
            }
            "ingerer-projet" => {
                let n = solo_core::projects::service::ingerer_projet(db, demande.projet_id).await?;
                (format!("{n} fichier(s)"), Some(n.to_string()))
            }
            autre => {
                // Le verbe existe (vérifié plus haut) mais rien ne sait encore
                // le dérouler. On le dit au lieu de l'ignorer.
                return Err(anyhow::anyhow!(
                    "« {autre} » est déclaré mais n'a pas encore de mise en œuvre \
                     dans l'agent."
                )
                .into());
            }
        };
        if let Some(s) = &sortie {
            if !s.is_empty() {
                derniere_sortie = Some(s.clone());
            }
        }
        executees.push(EtapeExecutee {
            verbe: etape.verbe.clone(),
            detail,
            sortie,
        });
    }

    // Le produit revient en mémoire : la boucle est fermée.
    let valeur = derniere_sortie.clone().unwrap_or_else(|| "fait".to_string());
    solo_core::memoire::noter(
        db,
        demande.projet_id,
        &complete.recette.produit,
        &valeur,
        ORIGINE,
    )
    .await?;

    Ok(Rapport {
        recette: complete.recette.code.clone(),
        produit: complete.recette.produit.clone(),
        etapes: executees,
        a_confirmer: Vec::new(),
        produit_ecrit: Some(valeur),
        regime,
    })
}

// ── La troisième issue (`archi-action-deportee`) ────────────────────────────
//
// « Une action que l'appareil courant ne sait pas exécuter est **déposée en
// file** à destination d'un agent capable […]. Le masquage devient l'exception,
// réservé à ce qu'aucun agent connu ne peut faire. »
//
// [`executer`] refuse quand une capacité manque — et refuser, c'est masquer sous
// un autre nom. La fonction ci-dessous est la **vraie** troisième issue : elle
// ne remplace pas `executer`, elle l'entoure.

/// Ce qu'il est advenu d'une demande.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "kebab-case", tag = "sortie")]
pub enum Sortie {
    /// Faite ici.
    Faite(Rapport),
    /// Déposée en file pour un agent capable.
    Deportee(solo_core::deport::ActionDeportee),
    /// **L'exception** : aucun agent connu n'en est capable.
    Masquee { capacite: String, parce_que: String },
}

/// La première capacité qu'une recette exige et que cet agent n'a pas.
async fn capacite_manquante(
    db: &Db,
    capacites: &Capacites,
    code: &str,
) -> AppResult<Option<String>> {
    let complete = solo_core::recette::obtenir(db, code)
        .await?
        .ok_or_else(|| anyhow::anyhow!("recette inconnue : « {code} »"))?;
    for etape in &complete.etapes {
        let Some(verbe) = solo_core::verbe::obtenir(&etape.verbe) else {
            continue;
        };
        if !capacites.couvre(verbe.capacite) {
            return Ok(Some(verbe.capacite.unwrap_or("aucune").to_string()));
        }
    }
    Ok(None)
}

/// **Faire ici, déporter, ou masquer** — dans cet ordre.
///
/// Le masquage n'arrive qu'en dernier recours, quand *aucun agent connu* n'est
/// capable. C'est la correction que la tâche demande : jusqu'ici, une capacité
/// manquante faisait échouer, donc disparaître.
pub async fn executer_ou_deporter(
    db: &Db,
    capacites: &Capacites,
    demande: &Demande,
) -> AppResult<Sortie> {
    let Some(capacite) = capacite_manquante(db, capacites, &demande.code).await? else {
        return Ok(Sortie::Faite(executer(db, capacites, demande).await?));
    };

    match solo_core::deport::issue(db, false, &capacite).await? {
        solo_core::deport::Issue::Masquer { parce_que } => {
            Ok(Sortie::Masquee { capacite, parce_que })
        }
        issue => Ok(Sortie::Deportee(
            solo_core::deport::deposer(db, demande.projet_id, &demande.code, &capacite, &issue)
                .await?,
        )),
    }
}

// ── Reprise après échec partiel (`archi-reprise`) ───────────────────────────
//
// « Quand une recette composite échoue en cours de route, **conserver les
// produits déjà obtenus**, les marquer comme acquis, et **signaler l'exécution
// comme incomplète**. La reprise repart de l'étage manquant. **Ni tout jeter, ni
// laisser croire à un succès.** »
//
// Les trois mots comptent :
//
// * **ni tout jeter** — les produits des étages franchis sont déjà en mémoire
//   (S26), et rien ne les défait. Aucune transaction n'enveloppe la montée : ce
//   serait précisément « tout jeter » ;
// * **ni laisser croire à un succès** — le rapport dit `complete: false`, nomme
//   l'étage manquant, et une ligne est consignée dans `execution` (S47) ;
// * **repartir de l'étage manquant** — sans aucun état : `reprise::echelle`
//   recalculée ne remet pas les étages dont le produit est connu.

/// Ce qu'un étage a donné.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Etage {
    pub recette: String,
    pub produit: String,
    /// `abouti`, `deja-acquis` (rien à faire) ou `echoue`.
    pub statut: String,
    pub detail: String,
}

pub const ABOUTI: &str = "abouti";
pub const DEJA_ACQUIS: &str = "deja-acquis";
pub const ECHOUE: &str = "echoue";

/// Ce qu'une montée d'échelle a produit.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RapportCompose {
    pub recette: String,
    pub etages: Vec<Etage>,
    /// **Faux dès qu'un étage a échoué.** C'est la moitié « ne pas laisser
    /// croire à un succès ».
    pub complete: bool,
    /// L'étage où ça s'est arrêté — celui d'où la reprise repartira.
    pub etage_manquant: Option<String>,
    /// Les concepts obtenus au cours de cette montée, et **conservés**.
    pub acquis: Vec<String>,
    pub parce_que: String,
}

/// **Monte l'échelle d'une recette composite**, étage par étage.
///
/// Chaque barreau passe par [`executer`] — donc par les quatre vérifications, y
/// compris la confirmation de l'irréversible. Un étage qui échoue arrête la
/// montée et **ne défait rien**.
pub async fn executer_compose(
    db: &Db,
    capacites: &Capacites,
    demande: &Demande,
) -> AppResult<RapportCompose> {
    let echelle = solo_core::reprise::echelle(db, demande.projet_id, &demande.code).await?;
    let mut etages = Vec::new();
    let mut acquis = Vec::new();
    let mut etage_manquant = None;
    let mut parce_que = String::new();

    for barreau in &echelle {
        // Un produit déjà connu ne se repaie pas — c'est la règle depuis S16, et
        // c'est aussi ce qui fait qu'une reprise ne refait pas ce qui a abouti.
        let etat = solo_core::recette::etat(db, demande.projet_id, &barreau.recette).await?;
        if etat.produit_connu {
            etages.push(Etage {
                recette: barreau.recette.clone(),
                produit: barreau.produit.clone(),
                statut: DEJA_ACQUIS.into(),
                detail: format!("« {} » est déjà connu : rien à refaire.", barreau.produit),
            });
            continue;
        }

        let tentative = executer(
            db,
            capacites,
            &Demande {
                projet_id: demande.projet_id,
                code: barreau.recette.clone(),
                confirme: demande.confirme,
            },
        )
        .await;

        match tentative {
            Ok(rapport) => {
                etages.push(Etage {
                    recette: barreau.recette.clone(),
                    produit: barreau.produit.clone(),
                    statut: ABOUTI.into(),
                    detail: format!("{} étape(s) déroulée(s).", rapport.etapes.len()),
                });
                if rapport.produit_ecrit.is_some() {
                    acquis.push(barreau.produit.clone());
                }
            }
            Err(e) => {
                let raison = e.to_string();
                etages.push(Etage {
                    recette: barreau.recette.clone(),
                    produit: barreau.produit.clone(),
                    statut: ECHOUE.into(),
                    detail: raison.clone(),
                });
                etage_manquant = Some(barreau.recette.clone());
                parce_que = format!(
                    "arrêt à « {} » : {raison} Ce qui était en dessous reste acquis \
                     ({}) ; la reprise repartira d'ici.",
                    barreau.recette,
                    if acquis.is_empty() {
                        "rien pour l'instant".to_string()
                    } else {
                        acquis.join(", ")
                    }
                );
                break;
            }
        }
    }

    let faits = etages
        .iter()
        .filter(|e| e.statut != ECHOUE)
        .count();
    solo_core::reprise::consigner(
        db,
        demande.projet_id,
        &solo_core::reprise::Compte {
            recette: demande.code.clone(),
            etages_faits: faits,
            etages_total: echelle.len(),
            etage_manquant: etage_manquant.clone(),
            parce_que: parce_que.clone(),
            acquis: acquis.clone(),
        },
    )
    .await?;

    Ok(RapportCompose {
        recette: demande.code.clone(),
        complete: etage_manquant.is_none(),
        etages,
        etage_manquant,
        acquis,
        parce_que,
    })
}

// Pas de fonction « aperçu » ici, et c'est délibéré : elle aurait dû partager le
// chemin de `executer` pour être fidèle, donc exécuter les recettes sans verbe
// irréversible. Une fonction nommée « aperçu » qui agit est un piège — la seule
// prévisualisation honnête est celle que `executer` rend déjà quand une
// confirmation manque, et le plan (`fournisseur::plan`) pour le reste.
