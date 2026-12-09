//! Dégradation, budget de densité, et l'endroit du reste — tâches
//! `intra-degradation`, `intra-budget-densite`, `intra-place-du-reste` et
//! `intra-preference-explication`.
//!
//! ## Pourquoi les quatre tâches sont dans un seul module
//!
//! L'idéation refuse qu'on les sépare, et l'objection est nette :
//!
//! > « Livrer le budget de densité sans l'endroit du reste produirait exactement
//! > le défaut que l'idéation cherche à supprimer. Les deux vont ensemble ou pas
//! > du tout. »
//!
//! Prises séparément, deux d'entre elles **se contredisent** : l'échelle de
//! dégradation dit que rien ne disparaît, le budget dit qu'une page est bornée.
//! C'est l'endroit du reste qui les réconcilie, en transformant le budget en
//! règle de **mise en avant** au lieu d'une règle d'**exclusion**.
//!
//! ## L'échelle
//!
//! | cran | ce qu'on montre | coût d'attention |
//! |---|---|---|
//! | `Plein` | tout | celui de la vue |
//! | `Partiel` | une partie | moindre |
//! | `AppelAAction` | de quoi ouvrir | faible |
//! | `Mention` | que la chose existe | ~ nul |
//!
//! **Pas de cinquième cran, et pas de zéro.** Le plancher est la mention, et il
//! ne se déclare pas : le cœur la fabrique à partir du libellé du sujet, qui
//! existe toujours. C'est ce qui rend « le système ne cache jamais rien »
//! vérifiable au lieu d'être un principe.
//!
//! ## Le budget
//!
//! Compté en **charge d'attention**, pas en composants :
//!
//! > « Compter les composants ferait qu'une page de dix badges et une page de dix
//! > diagrammes pèseraient pareil, ce qui est faux. »
//!
//! Deux seuils, comme les quotas d'assets (S54) : au premier on prévient et ça
//! passe, au second **on refuse à l'écriture**. Le refus à l'écriture évite le
//! seul mode d'échec qui compte — découvrir qu'une page est illisible une fois
//! qu'elle est remplie.

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::AppResult;
use crate::graphe::{Irresolu, Retenu};
use crate::resolution;
use crate::vue::{Ecart, Moment};

/// **Les quatre crans, et il n'y en a pas de cinquième.**
///
/// Fermé et dans le code, comme les verbes (S18) et les formats (S52), pour la
/// même raison : chaque cran suppose un comportement écrit. Un cinquième ajouté
/// en base n'aurait rien pour le rendre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cran {
    /// Montrer pleinement.
    Plein,
    /// Montrer une partie.
    Partiel,
    /// De quoi ouvrir la chose, sans la montrer.
    AppelAAction,
    /// Dire que la chose existe. **Le plancher.**
    Mention,
}

impl Cran {
    pub fn code(self) -> &'static str {
        match self {
            Cran::Plein => "plein",
            Cran::Partiel => "partiel",
            Cran::AppelAAction => "appel-a-l-action",
            Cran::Mention => "mention",
        }
    }

    pub fn depuis_code(code: &str) -> Option<Self> {
        match code.trim() {
            "plein" => Some(Cran::Plein),
            "partiel" => Some(Cran::Partiel),
            "appel-a-l-action" => Some(Cran::AppelAAction),
            "mention" => Some(Cran::Mention),
            _ => None,
        }
    }

    /// Le cran d'en dessous. `None` au plancher — **et c'est le seul `None` de
    /// l'échelle** : il n'y a pas de cran « rien ».
    pub fn dessous(self) -> Option<Cran> {
        match self {
            Cran::Plein => Some(Cran::Partiel),
            Cran::Partiel => Some(Cran::AppelAAction),
            Cran::AppelAAction => Some(Cran::Mention),
            Cran::Mention => None,
        }
    }

    /// Tous les crans, du plus riche au plancher.
    pub fn tous() -> [Cran; 4] {
        [Cran::Plein, Cran::Partiel, Cran::AppelAAction, Cran::Mention]
    }
}

/* ── Le budget de densité ────────────────────────────────────────────────── */

/// Au-delà, on **prévient** et ça passe.
///
/// Douze, c'est-à-dire quatre vues coûteuses ou douze mentions. Déclaré, jamais
/// dérivé d'une mesure : un seuil qui suit ce qu'il observe finit par
/// enregistrer l'encombrement du jour au lieu de le refuser (S34, S39).
pub const DENSITE_PREVIENT: i64 = 12;

/// Au-delà, on **refuse à l'écriture**.
pub const DENSITE_REFUSE: i64 = 20;

/// Ce que la vérification de densité a constaté.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Passe,
    /// Le premier seuil est franchi : ça passe, mais c'est consigné.
    Previent,
    /// Le second est franchi : refusé.
    Refuse,
}

/// Compare une charge aux deux seuils. Fonction **pure**, comme le tri du budget
/// de sollicitations (S40) : ce qui décide doit pouvoir être lu sans base.
pub fn verdict(charge: i64) -> Verdict {
    if charge > DENSITE_REFUSE {
        Verdict::Refuse
    } else if charge > DENSITE_PREVIENT {
        Verdict::Previent
    } else {
        Verdict::Passe
    }
}

/* ── La dégradation ──────────────────────────────────────────────────────── */

/// Un sujet montré, au cran auquel il a pu l'être.
#[derive(Debug, Clone, Serialize)]
pub struct Montre {
    pub sujet_code: String,
    pub cran: Cran,
    /// L'arbre retenu, ou `None` si c'est une mention fabriquée.
    pub arbre: Option<Retenu>,
    /// Le libellé du sujet — ce qu'affiche une mention.
    pub libelle: String,
    /// Ce qui a fait descendre d'un cran. Vide si le plein a tenu.
    pub parce_que: String,
    /// La charge d'attention effectivement consommée.
    pub charge: i64,
}

impl Montre {
    /// Vrai si ce sujet est descendu au plancher — c'est ce qui va dans
    /// l'endroit du reste.
    pub fn est_du_reste(&self) -> bool {
        self.cran == Cran::Mention
    }
}

/// Résout un sujet **à un cran donné**, en passant par la garde.
///
/// Par la garde et non par le graphe : la dégradation est le chemin normal d'un
/// affichage, et c'est exactement celui qui ne doit jamais repayer une
/// résolution (`intra-resolution-gardee`). Le cran fait partie de la clé.
pub async fn au_cran(
    db: &Db,
    projet_id: i64,
    sujet_code: &str,
    moment: Moment,
    capacites: &[String],
    cran: Cran,
) -> AppResult<Option<Retenu>> {
    Ok(
        resolution::resoudre_garde_au_cran(db, projet_id, sujet_code, moment, capacites, cran)
            .await?
            .arbre,
    )
}

/// **Pourquoi** aucun arbre n'a été trouvé à ce cran.
///
/// Sans cette fonction, la dégradation dirait « aucune vue au cran plein »
/// alors que la vérité peut être « la capacité `graphe` manque » ou « cette vue
/// n'a de sens qu'à l'examen ». Un sujet descendu doit dire la **vraie** raison :
/// c'est toute la différence entre expliquer et se justifier.
///
/// Appelée seulement quand `au_cran` a rendu `None` — donc jamais sur le chemin
/// heureux, et son coût ne pèse pas sur un affichage qui va bien.
async fn pourquoi_pas(
    db: &Db,
    projet_id: i64,
    sujet_code: &str,
    moment: Moment,
    capacites: &[String],
    cran: Cran,
) -> AppResult<String> {
    let resolution =
        crate::graphe::resoudre_au_cran(db, projet_id, sujet_code, moment, capacites, cran)
            .await?;

    for (_, irresolu) in &resolution.irresolus {
        match irresolu {
            Irresolu::ToutesEcartees(raisons) => {
                let dites: Vec<String> = raisons.iter().map(dire_ecart).collect();
                if !dites.is_empty() {
                    return Ok(dites.join(" ; "));
                }
            }
            Irresolu::MorceauManquant(sujet) => {
                return Ok(format!("il manque « {sujet} »"));
            }
            Irresolu::AucuneVue => {}
            Irresolu::TropProfond(n) => {
                return Ok(format!("plus de {n} étages de composition"));
            }
            Irresolu::TropDeResolutions(n) => {
                return Ok(format!("plus de {n} résolutions"));
            }
        }
    }
    Ok(format!("aucune vue déclarée au cran « {} »", cran.code()))
}

fn dire_ecart(ecart: &Ecart) -> String {
    match ecart {
        Ecart::CapaciteAbsente(c) => format!("cet écran ne sait pas rendre « {c} »"),
        Ecart::HorsDeSonMoment(m) => format!("cette forme n'a de sens qu'« {m} »"),
        Ecart::NonOpportune(d) => format!("pas opportun : {d}"),
    }
}

/// **Descend l'échelle jusqu'à ce que ça tienne.**
///
/// `plafond` est ce qui reste de budget d'attention pour ce sujet. On essaie le
/// cran le plus riche qui tient, et à défaut on descend — jusqu'à la mention,
/// qui tient toujours.
///
/// Ne rend jamais `None` : c'est toute la tâche.
pub async fn degrader(
    db: &Db,
    projet_id: i64,
    sujet_code: &str,
    moment: Moment,
    capacites: &[String],
    plafond: i64,
) -> AppResult<Montre> {
    let libelle = crate::sujet::par_code(db, sujet_code)
        .await?
        .map(|s| s.libelle)
        .unwrap_or_else(|| sujet_code.to_string());

    // Les raisons sont dédupliquées : une capacité manquante empêche tous les
    // crans, et le dire trois fois n'informe pas trois fois. C'est un message
    // qu'une personne va lire.
    let mut refus: Vec<String> = Vec::new();
    let noter = |raison: String, refus: &mut Vec<String>| {
        if !refus.contains(&raison) {
            refus.push(raison);
        }
    };

    for cran in Cran::tous() {
        if cran == Cran::Mention {
            break;
        }
        match au_cran(db, projet_id, sujet_code, moment, capacites, cran).await? {
            None => {
                let raison =
                    pourquoi_pas(db, projet_id, sujet_code, moment, capacites, cran).await?;
                noter(raison, &mut refus);
            }
            Some(arbre) if arbre.couts.attention > plafond => noter(
                format!(
                    "« {} » coûte {} d'attention, il en reste {plafond}",
                    cran.code(),
                    arbre.couts.attention
                ),
                &mut refus,
            ),
            Some(arbre) => {
                let charge = arbre.couts.attention;
                return Ok(Montre {
                    sujet_code: sujet_code.to_string(),
                    cran,
                    arbre: Some(arbre),
                    libelle,
                    parce_que: if refus.is_empty() {
                        String::new()
                    } else {
                        refus.join(" ; ")
                    },
                    charge,
                });
            }
        }
    }

    // **Le plancher.** Une vue déclarée au cran mention si elle existe, sinon
    // une mention fabriquée — qui ne coûte rien et ne peut pas échouer.
    let declaree = au_cran(db, projet_id, sujet_code, moment, capacites, Cran::Mention).await?;
    let charge = declaree.as_ref().map(|a| a.couts.attention).unwrap_or(0);
    Ok(Montre {
        sujet_code: sujet_code.to_string(),
        cran: Cran::Mention,
        arbre: declaree,
        libelle,
        parce_que: refus.join(" ; "),
        charge,
    })
}

/* ── La page, et l'endroit du reste ──────────────────────────────────────── */

/// Ce qu'une page montre, une fois le budget appliqué.
#[derive(Debug, Clone, Serialize)]
pub struct PageDense {
    /// Ce qui est montré au-dessus du plancher.
    pub montres: Vec<Montre>,
    /// **L'endroit du reste** : ce qui est descendu à la mention, avec de quoi
    /// l'ouvrir. Jamais vide sans raison, jamais caché.
    pub reste: Vec<Montre>,
    pub charge: i64,
    pub verdict: Verdict,
}

/// Applique le budget à une suite de sujets déclarés, dans l'ordre.
///
/// Les premiers sont servis pleinement ; à mesure que la charge monte, les
/// suivants descendent l'échelle. **Aucun n'est retiré** — ceux qui atteignent le
/// plancher vont dans `reste`, qui est un endroit de la page et non une poubelle.
///
/// C'est ce qui fait du budget une règle de mise en avant : l'ordre décide *qui*
/// est mis en avant, le budget décide *combien*. Exactement le partage du budget
/// de sollicitations (S40), où « le tri décide qui passe en premier, le budget
/// décide combien ».
pub async fn appliquer(
    db: &Db,
    projet_id: i64,
    sujets: &[String],
    moment: Moment,
    capacites: &[String],
) -> AppResult<PageDense> {
    let mut montres = Vec::new();
    let mut reste = Vec::new();
    let mut charge = 0;

    for sujet_code in sujets {
        let plafond = (DENSITE_PREVIENT - charge).max(0);
        let montre = degrader(db, projet_id, sujet_code, moment, capacites, plafond).await?;
        charge += montre.charge;
        if montre.est_du_reste() {
            reste.push(montre);
        } else {
            montres.push(montre);
        }
    }

    Ok(PageDense {
        montres,
        reste,
        charge,
        verdict: verdict(charge),
    })
}

/// **La charge déclarée** d'une page : ce qu'elle coûterait si tout tenait au
/// cran plein.
///
/// C'est cette valeur — et non la charge après dégradation — que le refus à
/// l'écriture regarde. Sinon, déclarer trop passerait toujours : la dégradation
/// ramènerait mécaniquement la charge sous le seuil, et le budget ne refuserait
/// jamais rien.
pub async fn charge_declaree(
    db: &Db,
    projet_id: i64,
    sujets: &[String],
    moment: Moment,
    capacites: &[String],
) -> AppResult<i64> {
    let mut total = 0;
    for sujet_code in sujets {
        if let Some(arbre) = au_cran(db, projet_id, sujet_code, moment, capacites, Cran::Plein)
            .await?
        {
            total += arbre.couts.attention;
        }
    }
    Ok(total)
}
