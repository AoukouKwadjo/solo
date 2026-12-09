//! Le journal des transitions — tâche d'idéation `archi-sync-journal`.
//!
//! « **Consigner les changements au lieu de comparer des états.** Un journal se
//! rejoue, se reprend là où il s'est interrompu, et **raconte ce qui s'est
//! passé** — ce qu'aucune comparaison d'états ne saura jamais dire. »
//!
//! S36 a créé la table et le troisième verbe du contrat de magasin. Cette
//! session-ci en fait ce que l'idéation décrit : trois propriétés, et rien
//! d'autre.
//!
//! | propriété | ce qu'elle donne |
//! |---|---|
//! | **se rejoue** | un magasin vide devient l'égal du magasin d'origine, sans jamais comparer leurs contenus |
//! | **se reprend** | une reprise interrompue repart du dernier rang atteint, pas du début |
//! | **raconte** | deux magasins au même état final ont pu y arriver autrement, et le journal le dit |
//!
//! ## Pourquoi consigner vaut mieux que comparer
//!
//! Comparer deux états demande de les avoir **tous les deux** sous la main, en
//! entier — ce qu'un appareil hors ligne, un navigateur ou un relais réseau ne
//! peuvent pas offrir. Un journal se lit par tranches, dans un seul sens, et se
//! reprend. C'est la même raison qui a fait choisir un **rang monotone** plutôt
//! qu'une date en S36 : rien qui suppose une autorité, une horloge partagée ou
//! une vue complète.
//!
//! ## On ne consigne que ce qui voyage
//!
//! Chaque genre de transition nomme la **table durable** (S41) qu'il concerne,
//! et un test le vérifie. Journaliser un changement sur une table dérivée
//! remplirait le canal de synchronisation de choses qui, par construction, ne
//! doivent pas y entrer.
//!
//! ## Ce que le rejeu couvre aujourd'hui
//!
//! Le contrat de magasin ne transporte que des **éléments canoniques** : c'est
//! sa raison d'être, et l'élargir fermerait la porte aux magasins pauvres (S36).
//! Une transition qui concerne autre chose est donc **journalisée et rendue
//! telle quelle** par le rejeu, dans `ignorees`, avec sa raison — plutôt que
//! passée sous silence, ce qui laisserait croire à une réplique complète.

use serde::Serialize;

use crate::db::Db;
use crate::error::AppResult;
use crate::magasin::{FiltreElements, Magasin, Transition};

/// Un élément a été porté (le genre du contrat, S36).
pub const ELEMENT_PORTE: &str = crate::magasin::ELEMENT_PORTE;
/// Une valeur a été écrite en mémoire.
pub const MEMOIRE_NOTEE: &str = "memoire-notee";

/// Un genre de transition, et ce qu'il concerne.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Genre {
    pub quoi: &'static str,
    /// La table durable concernée. **Durable** : voir le test de session.
    pub table: &'static str,
    /// Le contrat de magasin sait-il rejouer cette transition ?
    pub rejouable: bool,
    /// De quoi raconter sans rouvrir la ligne d'origine.
    pub phrase: &'static str,
}

/// **Le vocabulaire du journal.** Fermé, comme les verbes (S18) : ce qui se
/// consigne finira dans un canal de synchronisation, et un genre inventé à
/// chaud n'aurait de sens sur aucune autre machine.
pub const GENRES: &[Genre] = &[
    Genre {
        quoi: ELEMENT_PORTE,
        table: "element_connaissance",
        rejouable: true,
        phrase: "élément porté",
    },
    Genre {
        quoi: MEMOIRE_NOTEE,
        table: "memoire",
        rejouable: false,
        phrase: "valeur notée en mémoire",
    },
];

/// Le genre portant ce code.
pub fn genre(quoi: &str) -> Option<&'static Genre> {
    GENRES.iter().find(|g| g.quoi == quoi.trim())
}

/// **Le refus.** On ne consigne pas un changement dont personne ne saura dire ce
/// qu'il était en le relisant ailleurs.
pub fn exiger(quoi: &str) -> AppResult<&'static Genre> {
    genre(quoi).ok_or_else(|| {
        anyhow::anyhow!(
            "genre de transition inconnu : « {} ». Le vocabulaire du journal est fermé \
             ({}) : un genre inventé à chaud ne voudrait rien dire sur une autre machine.",
            quoi.trim(),
            GENRES.iter().map(|g| g.quoi).collect::<Vec<_>>().join(", ")
        )
        .into()
    })
}

/// **Consigne un changement.** Le point d'entrée des modules qui ne passent pas
/// par le contrat de magasin — la mémoire, aujourd'hui.
pub async fn consigner(db: &Db, quoi: &str, sujet: &str, detail: &str) -> AppResult<()> {
    let genre = exiger(quoi)?;
    sqlx::query("INSERT INTO journal (uid, quoi, sujet, detail) VALUES (?, ?, ?, ?)")
        .bind(crate::identite::nouvel_uid())
        .bind(genre.quoi)
        .bind(sujet)
        .bind(detail)
        .execute(db)
        .await?;
    Ok(())
}

// ── « Raconte ce qui s'est passé » ──────────────────────────────────────────

/// Un événement, lisible sans rouvrir quoi que ce soit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evenement {
    pub rang: i64,
    pub quoi: String,
    pub sujet: String,
    pub phrase: String,
}

/// Le récit depuis un rang. C'est ce qu'aucune comparaison d'états ne donnera :
/// deux magasins au même état final ont pu y arriver par des chemins
/// différents, et seul le journal sait lequel.
pub async fn recit(magasin: &dyn Magasin, depuis: Option<i64>) -> AppResult<Vec<Evenement>> {
    let transitions = magasin.journal(depuis).await?;
    Ok(transitions
        .into_iter()
        .map(|t| {
            let phrase = match genre(&t.quoi) {
                Some(g) if t.detail.trim().is_empty() => format!("{} : {}", g.phrase, t.sujet),
                Some(g) => format!("{} : {} — {}", g.phrase, t.sujet, t.detail),
                None => format!("{} : {}", t.quoi, t.sujet),
            };
            Evenement {
                rang: t.rang,
                quoi: t.quoi,
                sujet: t.sujet,
                phrase,
            }
        })
        .collect())
}

// ── Le journal comme canal d'observation (`archi-journal-notification`) ─────
//
// « Permettre aux couches hautes de **demander** au journal ce qui a changé
// depuis leur dernier passage, **au lieu d'être appelées**. Le magasin continue
// d'ignorer que l'interface existe. »
//
// Le sens de l'appel est renversé : personne ne s'inscrit *auprès du magasin*,
// personne ne lui passe de fonction à rappeler. Chacun vient demander, quand ça
// l'arrange, avec son propre curseur. Un test vérifie que `magasin.rs` ne
// connaît toujours ni auditeur, ni rappel, ni notification.

/// D'où un nouvel abonné commence. **Explicite** : deviner ferait, dans un cas,
/// rejouer tout l'historique à l'ouverture d'un écran, et dans l'autre, manquer
/// silencieusement ce qui s'est passé avant l'inscription.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Depart {
    /// Depuis le début du journal — ce que veut une ingestion incrémentale qui
    /// n'a encore rien lu.
    Origine,
    /// À partir de maintenant — ce que veut un écran qui vient de s'ouvrir.
    Maintenant,
}

/// Un lecteur et son curseur.
#[derive(Debug, Clone, PartialEq, Serialize, sqlx::FromRow)]
pub struct Abonnement {
    pub nom: String,
    pub rang: i64,
    pub maj_le: String,
}

/// Ce qu'un abonné n'a pas encore vu.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Nouveautes {
    pub abonne: String,
    pub evenements: Vec<Evenement>,
    /// Le rang à accuser une fois le traitement fait. `None` = rien de neuf.
    pub a_accuser: Option<i64>,
}

/// Inscrit un lecteur. Idempotent : réinscrire ne remet pas le curseur à zéro —
/// ce serait le meilleur moyen de tout retraiter à chaque redémarrage.
pub async fn s_abonner(
    db: &Db,
    magasin: &dyn Magasin,
    nom: &str,
    depart: Depart,
) -> AppResult<Abonnement> {
    let nom = nom.trim();
    if nom.is_empty() {
        return Err(anyhow::anyhow!("un abonné se nomme : le curseur est rangé sous ce nom").into());
    }
    let rang = match depart {
        Depart::Origine => 0,
        Depart::Maintenant => magasin
            .journal(None)
            .await?
            .iter()
            .map(|t| t.rang)
            .max()
            .unwrap_or(0),
    };
    sqlx::query("INSERT INTO abonne (nom, rang) VALUES (?, ?) ON CONFLICT(nom) DO NOTHING")
        .bind(nom)
        .bind(rang)
        .execute(db)
        .await?;
    abonnement(db, nom)
        .await?
        .ok_or_else(|| anyhow::anyhow!("abonné introuvable après inscription").into())
}

/// Le curseur d'un lecteur, `None` s'il n'est pas inscrit.
pub async fn abonnement(db: &Db, nom: &str) -> AppResult<Option<Abonnement>> {
    let a = sqlx::query_as::<_, Abonnement>("SELECT nom, rang, maj_le FROM abonne WHERE nom = ?")
        .bind(nom.trim())
        .fetch_optional(db)
        .await?;
    Ok(a)
}

/// Tous les lecteurs et où ils en sont.
pub async fn abonnes(db: &Db) -> AppResult<Vec<Abonnement>> {
    let lignes =
        sqlx::query_as::<_, Abonnement>("SELECT nom, rang, maj_le FROM abonne ORDER BY nom")
            .fetch_all(db)
            .await?;
    Ok(lignes)
}

/// **Ce qui a changé depuis le dernier passage de ce lecteur.**
///
/// Ne fait **pas** avancer le curseur : voir [`accuser`]. Un lecteur qui tombe
/// entre la lecture et le traitement retrouvera les mêmes événements — mieux
/// vaut les revoir que les perdre, puisqu'ils sont idempotents (S42).
pub async fn nouveautes(db: &Db, magasin: &dyn Magasin, nom: &str) -> AppResult<Nouveautes> {
    let abonne = abonnement(db, nom).await?.ok_or_else(|| {
        anyhow::anyhow!(
            "« {} » n'est pas inscrit. Un lecteur dit d'où il part (origine ou \
             maintenant) : le deviner ferait, dans un cas, rejouer tout l'historique, \
             et dans l'autre, manquer ce qui s'est passé avant lui.",
            nom.trim()
        )
    })?;

    let depuis = (abonne.rang > 0).then_some(abonne.rang);
    let evenements = recit(magasin, depuis).await?;
    let a_accuser = evenements.last().map(|e| e.rang);
    Ok(Nouveautes {
        abonne: abonne.nom,
        evenements,
        a_accuser,
    })
}

/// Avance le curseur après traitement. **Ne recule jamais** : un accusé plus
/// ancien serait une demande de retraiter, qui se formule en se réinscrivant.
pub async fn accuser(db: &Db, nom: &str, rang: i64) -> AppResult<()> {
    sqlx::query(
        "UPDATE abonne SET rang = MAX(rang, ?), \
         maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE nom = ?",
    )
    .bind(rang.max(0))
    .bind(nom.trim())
    .execute(db)
    .await?;
    Ok(())
}

// ── « Se rejoue, se reprend » ───────────────────────────────────────────────

/// Une transition que le rejeu n'a pas su appliquer, et pourquoi.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ignoree {
    pub rang: i64,
    pub quoi: String,
    pub sujet: String,
    pub parce_que: String,
}

/// Ce qu'un rejeu a fait.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Rejeu {
    pub appliquees: usize,
    pub ignorees: Vec<Ignoree>,
    /// Dernier rang **traité**. C'est de là qu'on reprend — et c'est la seule
    /// chose qu'il faut retenir entre deux tentatives.
    pub rang_atteint: Option<i64>,
}

/// **Rejoue le journal d'un magasin sur un autre**, dans l'ordre des rangs.
///
/// Le journal dit *ce qui* a changé ; la valeur, elle, se lit dans le magasin
/// source. C'est exactement « consigner les changements au lieu de comparer des
/// états » : on ne compare jamais les deux contenus, on suit le fil.
///
/// `limite` borne le nombre de transitions traitées — c'est ce qui permet de
/// prouver la reprise, et ce qui permettra plus tard de rejouer par tranches
/// sans tenir toute la file en mémoire.
pub async fn rejouer(
    source: &dyn Magasin,
    cible: &dyn Magasin,
    depuis: Option<i64>,
    limite: Option<usize>,
) -> AppResult<Rejeu> {
    let mut transitions = source.journal(depuis).await?;
    if let Some(n) = limite {
        transitions.truncate(n);
    }
    let mut rejeu = Rejeu::default();

    for t in &transitions {
        rejeu.rang_atteint = Some(t.rang);
        let Some(genre) = genre(&t.quoi) else {
            rejeu.ignorees.push(ignoree(
                t,
                "genre inconnu de ce binaire : une version plus récente a consigné \
                 quelque chose que celle-ci ne sait pas relire.",
            ));
            continue;
        };
        if !genre.rejouable {
            rejeu.ignorees.push(ignoree(
                t,
                "le contrat de magasin ne transporte que des éléments canoniques (S36) : \
                 cette transition est consignée, pas répliquée.",
            ));
            continue;
        }

        // Le journal nomme le sujet ; le contenu se lit dans la source.
        let trouves = source
            .retrouver(&FiltreElements::default())
            .await?
            .into_iter()
            .filter(|e| e.uid == t.sujet)
            .collect::<Vec<_>>();
        if trouves.is_empty() {
            rejeu.ignorees.push(ignoree(
                t,
                "le sujet n'est plus dans le magasin source : il a été porté puis retiré, \
                 et le rejeu ne recrée pas ce qui n'existe plus.",
            ));
            continue;
        }
        rejeu.appliquees += cible.porter(&trouves).await?;
    }
    Ok(rejeu)
}

fn ignoree(t: &Transition, parce_que: &str) -> Ignoree {
    Ignoree {
        rang: t.rang,
        quoi: t.quoi.clone(),
        sujet: t.sujet.clone(),
        parce_que: parce_que.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_vocabulaire_est_ferme_et_sans_doublon() {
        let mut vus = std::collections::BTreeSet::new();
        for g in GENRES {
            assert!(vus.insert(g.quoi), "« {} » déclaré deux fois", g.quoi);
            assert!(!g.phrase.trim().is_empty(), "« {} » sans phrase", g.quoi);
        }
        assert!(exiger("element-invente").is_err());
    }

    #[test]
    fn on_ne_consigne_que_ce_qui_voyage() {
        // Le lien avec S41 : journaliser une table dérivée remplirait le canal
        // de synchronisation de ce qui, par construction, n'y entre pas.
        for g in GENRES {
            assert_eq!(
                crate::extraction::nature(g.table),
                Some(crate::extraction::Nature::Durable),
                "« {} » consigne des changements sur « {} », qui ne voyage pas",
                g.quoi,
                g.table
            );
        }
    }
}
