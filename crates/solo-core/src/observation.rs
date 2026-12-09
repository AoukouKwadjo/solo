//! L'auto-audit des déclarations — tâche d'idéation `archi-signature-recette`.
//!
//! « Calculer la **signature** d'une recette — ingrédients, produit, verbes — et
//! signaler deux signatures identiques comme quasi-doublon. Produire les
//! observations calculables. »
//!
//! ## Le problème que ça traite
//!
//! L'Ishikawa `archi-derive-declarative` place la duplication en tête de la
//! dégradation : *« trois noms pour la même idée, et plus personne ne retrouve
//! l'existant »*. S15 a traité la duplication du **vocabulaire** (deux concepts
//! pour la même chose). Reste celle des **recettes** : deux enchaînements
//! identiques sous deux noms, ce qu'aucun contrôle de nom ne peut voir.
//!
//! La signature est la parade déterministe : mêmes ingrédients, même produit,
//! mêmes verbes → même signature, quel que soit le nom. Ça n'attrape pas tout —
//! l'idéation le dit — mais ça attrape les vrais cas.
//!
//! ## Observation n'est pas anomalie
//!
//! Une **anomalie** porte sur les données d'un projet et a un `projet_id`. Une
//! **observation** porte sur les déclarations, qui sont globales : deux recettes
//! en double le sont pour tout le monde.
//!
//! ## Observations d'exploitation — `archi-observations-perf` (S39)
//!
//! « Étendre l'auto-audit à la **vitesse et au volume**, à partir des compteurs
//! déjà prévus : opération au-dessus du seuil de sa classe, recette nettement
//! plus lente qu'à son habitude, résolution anormalement large, opération
//! manifestement mal classée — auquel cas **c'est la déclaration qu'il faut
//! corriger, jamais le seuil**. »
//!
//! Quatre genres de plus, et une règle qui les gouverne tous les quatre : **une
//! observation vise une déclaration, jamais une constante**. Un audit qui
//! conseillerait de relever un seuil parce que la mesure le dépasse ferait
//! disparaître le problème au lieu de le montrer — c'est exactement le piège que
//! `archi-classe-operation` (S34) désamorce. Un test lit les messages produits et
//! refuse le vocabulaire de la complaisance (« augmente le seuil », « ajuste le
//! seuil »).
//!
//! ### Les deux prudences, consignées comme l'idéation le demande
//!
//! 1. **Mesurer coûte une écriture de plus par exécution.** C'est vrai, c'est
//!    négligeable à cette échelle, et c'est pourquoi la mesure est un `UPDATE`
//!    sur une ligne et non un `INSERT` (S38). L'audit, lui, n'écrit **rien**
//!    pendant l'exécution : il se passe entièrement après coup, à la demande.
//! 2. **Le journal ne doit pas devenir le goulot qu'il est chargé d'observer.**
//!    D'où l'absence d'historique des durées : une seule valeur, la dernière
//!    (migration 0026). On perd la finesse statistique, on garde la question
//!    utile — « est-ce que ça vient de déraper ? ».
//!
//! ## Ce qui n'est toujours pas calculable
//!
//! « Déclencheur qui n'aboutit jamais » attend que les déclencheurs passent par
//! un point d'exécution mesuré ; aujourd'hui, seule une recette déroulée écrit
//! un compteur. Le produire au jugé donnerait des observations fausses — pire
//! qu'aucune.

use serde::Serialize;
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Deux déclarations font la même chose sous deux noms.
pub const QUASI_DOUBLON: &str = "quasi-doublon";
/// Un ingrédient exigé qu'aucune voie déclarée ne sait livrer, nulle part.
pub const INGREDIENT_SANS_FOURNISSEUR: &str = "ingredient-sans-fournisseur";

// ── Observations d'exploitation (`archi-observations-perf`) ─────────────────

/// La recette dépasse, en moyenne, le seuil de la classe qu'elle déclare.
pub const OPERATION_AU_DESSUS_DU_SEUIL: &str = "operation-au-dessus-du-seuil";
/// La recette tient largement dans une classe plus rapide que celle déclarée —
/// elle attend, ou bloque, pour rien.
pub const OPERATION_TROP_CLASSEE: &str = "operation-trop-classee";
/// La dernière exécution a été nettement plus lente que son habitude.
pub const RECETTE_EN_DERIVE: &str = "recette-en-derive";
/// La recette engage, telle qu'elle est déclarée, plus de résolutions que la
/// borne : son plan sera tronqué avant d'avoir tout dit (S35).
pub const RESOLUTION_LARGE: &str = "resolution-large";

/// « Nettement » plus lente : trois fois son habitude.
///
/// **Constante déclarée** (S34) : un facteur calculé sur la dispersion observée
/// s'élargirait à mesure que l'outil se dégrade, jusqu'à ne plus rien signaler.
pub const DERIVE_FACTEUR: i64 = 3;

/// En dessous de ce plancher, une dérive relative ne veut rien dire : passer de
/// 2 ms à 8 ms est un facteur 4 qui ne dérange personne.
pub const DERIVE_PLANCHER_MS: i64 = 50;

/// Un constat sur les déclarations.
#[derive(Debug, Clone, Serialize, FromRow, PartialEq)]
pub struct Observation {
    pub id: i64,
    pub uid: String,
    pub genre: String,
    pub sujet: String,
    pub detail: String,
    pub maj_le: String,
}

/// Consigne une observation. La constater dix fois n'en fait pas dix.
pub async fn signaler(db: &Db, genre: &str, sujet: &str, detail: &str) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO observation (uid, genre, sujet, detail) VALUES (?, ?, ?, ?) \
         ON CONFLICT(genre, sujet) DO UPDATE SET \
           detail = excluded.detail, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(genre)
    .bind(sujet)
    .bind(detail)
    .execute(db)
    .await?;
    Ok(())
}

/// Les observations, les plus récemment constatées d'abord.
pub async fn lister(db: &Db) -> AppResult<Vec<Observation>> {
    let lignes = sqlx::query_as::<_, Observation>(
        "SELECT id, uid, genre, sujet, detail, maj_le FROM observation \
         ORDER BY maj_le DESC, genre, sujet",
    )
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Efface un genre avant de le recalculer : un problème corrigé doit disparaître
/// de la liste, sinon elle devient un bruit de fond qu'on cesse de lire.
pub async fn purger(db: &Db, genre: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM observation WHERE genre = ?")
        .bind(genre)
        .execute(db)
        .await?;
    Ok(())
}

/// **La signature d'une recette** : ce qu'elle exige, ce qu'elle produit, ce
/// qu'elle enchaîne — indépendamment de son nom.
///
/// Les ingrédients sont **triés** (leur ordre de déclaration ne change pas ce
/// que la recette fait), les verbes **non** (l'ordre d'un enchaînement en fait
/// partie). Le caractère requis compte : exiger une chose ou la souhaiter n'est
/// pas la même recette.
pub fn signature(recette: &crate::recette::RecetteComplete) -> String {
    let mut ingredients: Vec<String> = recette
        .ingredients
        .iter()
        .map(|i| format!("{}{}", i.concept, if i.requis { "!" } else { "?" }))
        .collect();
    ingredients.sort();

    let verbes: Vec<&str> = recette.etapes.iter().map(|e| e.verbe.as_str()).collect();

    format!(
        "{} ← [{}] via [{}]",
        recette.recette.produit,
        ingredients.join(","),
        verbes.join(",")
    )
}

/// Ce qu'un audit a trouvé.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Audit {
    pub quasi_doublons: u32,
    pub ingredients_sans_fournisseur: u32,
    // ── Exploitation (`archi-observations-perf`) ────────────────────────────
    pub operations_au_dessus_du_seuil: u32,
    pub operations_trop_classees: u32,
    pub recettes_en_derive: u32,
    pub resolutions_larges: u32,
}

/// **La largeur déclarée d'une recette** : combien de résolutions son plan
/// engagerait, telle qu'elle est écrite.
///
/// Se calcule sur les déclarations seules, sans projet et sans rien exécuter —
/// une observation porte sur ce qui est déclaré. Le parcours est itératif et
/// borné par [`crate::fournisseur::PROFONDEUR_MAX`] ; les cycles sont déjà
/// refusés à l'écriture (S25), la visite marquée est une ceinture de plus.
///
/// On compte **au plus large** : les voies de tous les projets sont prises,
/// pas seulement celles du socle. Une observation qui ne se déclencherait que
/// pour le projet moyen manquerait celui où ça fait mal.
pub async fn largeur_declaree(db: &Db, code: &str) -> AppResult<usize> {
    let mut vus: std::collections::BTreeSet<String> = Default::default();
    let mut file = vec![(code.to_string(), 0usize)];
    let mut total = 0usize;

    while let Some((recette, etage)) = file.pop() {
        if etage > crate::fournisseur::PROFONDEUR_MAX || !vus.insert(recette.clone()) {
            continue;
        }
        let ingredients: Vec<String> = sqlx::query_scalar(
            "SELECT i.concept FROM recette_ingredient i \
             JOIN recette r ON r.id = i.recette_id \
             WHERE r.code = ? AND r.actif = 1 AND i.requis = 1",
        )
        .bind(&recette)
        .fetch_all(db)
        .await?;
        total += ingredients.len();

        for concept in ingredients {
            let sous: Vec<String> = sqlx::query_scalar(
                "SELECT DISTINCT cible FROM fournisseur \
                 WHERE concept = ? AND genre = 'recette' AND actif = 1 \
                   AND cible IS NOT NULL AND cible <> ''",
            )
            .bind(&concept)
            .fetch_all(db)
            .await?;
            for cible in sous {
                file.push((cible, etage + 1));
            }
        }
    }
    Ok(total)
}

/// **Passe l'auto-audit** sur les déclarations et consigne ce qu'il trouve.
///
/// Purge d'abord les deux genres qu'il recalcule : ce qui a été corrigé doit
/// disparaître, sinon la liste ne se vide jamais.
pub async fn auditer(db: &Db) -> AppResult<Audit> {
    purger(db, QUASI_DOUBLON).await?;
    purger(db, INGREDIENT_SANS_FOURNISSEUR).await?;

    let recettes = crate::recette::lister(db).await?;

    // ── Quasi-doublons : même signature, noms différents ────────────────────
    let mut par_signature: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for r in &recettes {
        par_signature
            .entry(signature(r))
            .or_default()
            .push(r.recette.code.clone());
    }
    let mut quasi_doublons = 0;
    for (signature, codes) in &par_signature {
        if codes.len() < 2 {
            continue;
        }
        for code in codes {
            let autres: Vec<&str> = codes
                .iter()
                .filter(|c| *c != code)
                .map(String::as_str)
                .collect();
            signaler(
                db,
                QUASI_DOUBLON,
                code,
                &format!(
                    "« {code} » fait exactement la même chose que {} — même signature : \
                     {signature}. Garde-en une, ou distingue-les explicitement ; deux \
                     recettes identiques sous deux noms, c'est une que personne ne trouvera.",
                    autres.join(", ")
                ),
            )
            .await?;
            quasi_doublons += 1;
        }
    }

    // ── Ingrédients qu'aucune voie ne sait livrer, nulle part ───────────────
    let orphelins: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT i.concept FROM recette_ingredient i \
         JOIN recette r ON r.id = i.recette_id AND r.actif = 1 \
         WHERE NOT EXISTS ( \
            SELECT 1 FROM fournisseur f WHERE f.concept = i.concept AND f.actif = 1 \
         ) ORDER BY i.concept",
    )
    .fetch_all(db)
    .await?;
    for concept in &orphelins {
        signaler(
            db,
            INGREDIENT_SANS_FOURNISSEUR,
            concept,
            &format!(
                "« {concept} » est exigé par au moins une recette, et aucune voie déclarée \
                 ne sait le livrer — nulle part. Déclare un fournisseur (une question suffit), \
                 sinon toute recette qui en dépend restera en impasse."
            ),
        )
        .await?;
    }

    // ── Exploitation : vitesse et volume (`archi-observations-perf`) ────────
    let exploitation = auditer_exploitation(db, &recettes).await?;

    Ok(Audit {
        quasi_doublons,
        ingredients_sans_fournisseur: orphelins.len() as u32,
        ..exploitation
    })
}

/// Les quatre observations d'exploitation. Séparée d'`auditer` parce qu'elle ne
/// regarde pas les mêmes choses : les autres lisent des déclarations, celle-ci
/// **confronte une déclaration à ce qui s'est réellement passé**.
async fn auditer_exploitation(
    db: &Db,
    recettes: &[crate::recette::RecetteComplete],
) -> AppResult<Audit> {
    for genre in [
        OPERATION_AU_DESSUS_DU_SEUIL,
        OPERATION_TROP_CLASSEE,
        RECETTE_EN_DERIVE,
        RESOLUTION_LARGE,
    ] {
        purger(db, genre).await?;
    }

    let mut audit = Audit::default();

    for r in recettes {
        let code = &r.recette.code;

        // ── Volume : la résolution que la déclaration engage ────────────────
        let largeur = largeur_declaree(db, code).await?;
        if largeur > crate::fournisseur::RESOLUTIONS_MAX {
            signaler(
                db,
                RESOLUTION_LARGE,
                code,
                &format!(
                    "« {code} » engage {largeur} résolutions telle qu'elle est déclarée, \
                     pour une borne de {}. Son plan sera **tronqué** avant d'avoir tout \
                     dit : ce qui manque en bas de la chaîne ne sera jamais demandé. \
                     Découpe la recette, ou note en mémoire ce qui n'a pas à être \
                     redemandé à chaque fois.",
                    crate::fournisseur::RESOLUTIONS_MAX
                ),
            )
            .await?;
            audit.resolutions_larges += 1;
        }

        // ── Vitesse : ce qui a été mesuré, comparé à ce qui a été déclaré ───
        let Some(mesure) = crate::mesure::lire(db, crate::mesure::RECETTE, code).await? else {
            continue;
        };
        if !mesure.concluante() {
            continue;
        }

        // Dérive : comparée à **son propre passé**, jamais à un seuil.
        if let Some(habitude) = mesure.derive_de(DERIVE_FACTEUR, DERIVE_PLANCHER_MS) {
            signaler(
                db,
                RECETTE_EN_DERIVE,
                code,
                &format!(
                    "la dernière exécution de « {code} » a pris {} ms, contre {habitude} ms \
                     habituellement — au moins {DERIVE_FACTEUR} fois plus. Ce n'est comparé \
                     à aucun seuil : c'est cette recette-là qui a changé de comportement, \
                     ou ce qu'elle appelle.",
                    mesure.derniere_duree_ms
                ),
            )
            .await?;
            audit.recettes_en_derive += 1;
        }

        let Some(constate) = mesure.cout_constate_ms() else {
            continue;
        };
        let declaree = r.recette.classe.trim();
        let Some(classe) = crate::operation::classe(declaree) else {
            continue;
        };

        if constate > classe.seuil_ms as i64 {
            // **Jamais « relève le seuil ».** Un seuil qui suit la mesure
            // normalise la lenteur, et plus rien ne dépasse (S34).
            let juste = crate::operation::CLASSES
                .iter()
                .find(|c| constate <= c.seuil_ms as i64)
                .map(|c| c.code);
            signaler(
                db,
                OPERATION_AU_DESSUS_DU_SEUIL,
                code,
                &format!(
                    "« {code} » se déclare « {declaree} » (≤ {} ms) et prend {constate} ms \
                     par aboutissement. {} Le seuil, lui, ne bouge pas : il dit ce qu'on \
                     accepte d'attendre, pas ce qu'on observe.",
                    classe.seuil_ms,
                    match juste {
                        Some(c) => format!("Déclare-la « {c} », ou rends-la plus rapide."),
                        None => "Aucune classe ne la contient : elle doit être découpée, ou \
                                 partir en file et rendre la main."
                            .to_string(),
                    }
                ),
            )
            .await?;
            audit.operations_au_dessus_du_seuil += 1;
        } else if let Some(plus_serree) = crate::operation::CLASSES
            .iter()
            .find(|c| constate <= c.seuil_ms as i64 && c.seuil_ms < classe.seuil_ms)
        {
            // L'autre sens compte aussi : une recette déclarée longue part en
            // file (S34). Si elle tient en 40 ms, on diffère pour rien.
            signaler(
                db,
                OPERATION_TROP_CLASSEE,
                code,
                &format!(
                    "« {code} » se déclare « {declaree} » mais prend {constate} ms par \
                     aboutissement : « {} » suffirait (≤ {} ms). Déclarée trop haut, elle \
                     est différée sans raison — et l'attente annoncée à l'écran est fausse.",
                    plus_serree.code, plus_serree.seuil_ms
                ),
            )
            .await?;
            audit.operations_trop_classees += 1;
        }
    }

    Ok(audit)
}
