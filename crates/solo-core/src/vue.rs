//! La table de routage des vues — tâche `intra-vue-table`.
//!
//! « Déclarer, pour un sujet, **quelles vues savent le montrer**. […] C'est la
//! pièce centrale de l'idéation. Tout ce qui suit la suppose. »
//!
//! ## Le même problème que l'arbitrage des voies
//!
//! « Par où obtenir cette valeur ? » et « par où montrer ce sujet ? » ont la
//! même forme : plusieurs candidats, deux coûts qu'on ne peut pas additionner,
//! une portée en cascade, un moment qui tranche. Ce module est donc le miroir de
//! [`crate::fournisseur`], **jusqu'à l'échelle des coûts** (0..3) — et ce détail
//! n'en est pas un : c'est ce qui permettra à `fournisseur::ordre_couts` d'être
//! réutilisée telle quelle au lieu d'être recopiée.
//!
//! ## Ce que le cœur ne sait pas
//!
//! Il ne sait pas ce qu'est `carte-graphe`. La cible est un **nom**, transporté
//! comme le nom d'un verbe l'est vers l'agent. C'est ce qui rend le client
//! remplaçable : deux clients peuvent servir les mêmes noms avec des composants
//! différents. Sans cette opacité, la même interface ne pourrait pas tourner
//! dans la fenêtre **et** dans un navigateur.
//!
//! Il ne sait pas non plus ce que le client sait faire. `capacite_requise` est
//! une chaîne opaque, et c'est **l'appelant** qui fournit la liste de ce dont il
//! est capable — exactement le partage de `archi-capacites` : le cœur nomme,
//! l'agent tranche.
//!
//! ## Trois refus à l'écriture
//!
//! 1. **Sujet inconnu** — sinon la vue ne montrerait rien, sans erreur (S10).
//! 2. **Genre inconnu** — hors du registre `genre-vue`.
//! 3. **Coût hors échelle** — porté par le schéma.
//!
//! Le premier est le seul qui demande une jointure, et c'est le plus utile :
//! c'est celui qui empêche l'écran vide silencieux.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;
use crate::registre;
use crate::sujet;

/// Registre (ouvert) des genres de vues.
pub const REGISTRE_GENRE: &str = "genre-vue";

/// **Le moment de présentation** — tâche `intra-vue-moment`.
///
/// Il ne mesure rien et ne se stocke pas : c'est un paramètre d'appel qui dit
/// **laquelle des deux dimensions domine**. Sans lui, deux coûts non sommables
/// ne donnent pas un ordre mais un front de Pareto : il n'existe alors aucun
/// optimum, donc aucun résultat reproductible.
///
/// > « Le moment n'est pas un raffinement d'ergonomie, c'est ce qui rend le
/// > problème posé. »
///
/// ## Pourquoi ce n'est pas `fournisseur::Moment`
///
/// Les deux enums ont la même **forme** — deux variantes, l'une privilégiant la
/// machine, l'autre l'attention — mais pas le même **sens**. « Au repos » et
/// « en exécution » décrivent ce que fait la machine ; « au coup d'œil » et
/// « à l'examen » décrivent ce que fait la personne. Réutiliser le premier
/// vocabulaire pour la présentation obligerait à traduire mentalement à chaque
/// lecture.
///
/// Ce qui est partagé, c'est la **règle**, pas le vocabulaire : [`Moment::en_arbitrage`]
/// traduit, et l'ordre lui-même reste en un seul exemplaire dans
/// `fournisseur::ordre_couts` (`intra-ordre-partage`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Moment {
    /// On balaie l'écran. L'attention est **rare** : la vue qui en coûte le
    /// moins gagne, même si elle en dit moins.
    #[default]
    CoupDOeil,
    /// On est venu chercher quelque chose. L'attention est **disponible** :
    /// c'est le coût de rendu qui départage, et la richesse devient un
    /// avantage plutôt qu'une dépense.
    Examen,
}

impl Moment {
    /// Code échangé avec le client.
    pub fn code(self) -> &'static str {
        match self {
            Moment::CoupDOeil => "coup-d-oeil",
            Moment::Examen => "examen",
        }
    }

    /// Relit un code. Une valeur inconnue vaut « n'importe quel moment » plutôt
    /// que d'échouer — même politique que `fournisseur::Moment` : un moment mal
    /// orthographié ne doit pas faire disparaître une vue.
    pub fn depuis_code(code: &str) -> Option<Self> {
        match code.trim() {
            "coup-d-oeil" | "coup-d'oeil" | "coup-doeil" => Some(Moment::CoupDOeil),
            "examen" => Some(Moment::Examen),
            _ => None,
        }
    }

    /// La traduction vers le vocabulaire de l'arbitrage des voies.
    ///
    /// C'est **tout** ce que la présentation ajoute à la règle d'ordre : une
    /// correspondance de deux lignes. Le classement, lui, n'est pas réécrit.
    ///
    /// - au **coup d'œil**, l'attention est rare → même régime qu'une exécution
    ///   en cours, où interrompre coûte cher ;
    /// - à l'**examen**, l'attention est disponible → même régime que le repos,
    ///   où c'est la machine qu'on épargne.
    pub fn en_arbitrage(self) -> crate::fournisseur::Moment {
        match self {
            Moment::CoupDOeil => crate::fournisseur::Moment::Execution,
            Moment::Examen => crate::fournisseur::Moment::Repos,
        }
    }
}

/// Une vue déclarée.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Vue {
    pub id: i64,
    pub uid: String,
    pub sujet_code: String,
    pub genre: String,
    /// **Opaque au cœur** : le nom d'un composant, relu par le client seul.
    pub cible: String,
    /// Ce que coûte à la machine de produire cette forme (0..3).
    pub cout_rendu: i64,
    /// Ce que coûte à la personne de la lire (0..3).
    pub cout_attention: i64,
    /// `None` = le socle, tous projets. `Some` = ce projet seulement.
    pub projet_id: Option<i64>,
    pub capacite_requise: Option<String>,
    /// Le moment où cette vue a un sens **du tout**. `None` = les deux.
    ///
    /// À ne pas confondre avec le classement : une vue chère reste choisissable
    /// quand rien de mieux n'existe, une vue hors de son moment ne l'est pas.
    pub moment_opportun: Option<String>,
    /// Condition d'état qui rend la vue opportune (`declencheur::CONDITIONS`).
    pub condition_opportune: Option<String>,
    /// Ce que la condition désigne : une recette, un concept, un genre d'anomalie.
    pub sujet_opportun: Option<String>,
    /// Vraie si la vue résume — explication, agrégat, visualisation.
    pub synthese: bool,
    pub cible_brut: Option<String>,
    /// À quel cran de l'échelle de dégradation cette vue montre son sujet.
    ///
    /// `plein` par défaut : une vue déclarée sans précision montre tout. Les
    /// crans du dessous se déclarent explicitement, parce qu'ils supposent qu'on
    /// ait décidé **quoi** montrer en moins.
    pub cran: String,
    pub actif: bool,
}

impl Vue {
    /// Le couple de coûts, dans l'ordre attendu par `fournisseur::ordre_couts`.
    ///
    /// L'ordre des deux membres n'est pas anodin : le premier est la dimension
    /// « machine », le second la dimension « attention ». Les inverser
    /// retournerait silencieusement tout le classement.
    pub fn couts(&self) -> (i64, i64) {
        (self.cout_rendu, self.cout_attention)
    }

    /// Cette vue est-elle rendable par un client qui sait faire `capacites` ?
    ///
    /// Une vue sans capacité requise l'est toujours. Une vue dont la capacité
    /// manque **n'est pas masquée** : elle est simplement écartée du choix, et
    /// c'est l'échelle de dégradation (`intra-degradation`) qui décidera de ce
    /// qu'on montre à la place. Le masquage a été aboli par l'idéation.
    pub fn rendable_par(&self, capacites: &[String]) -> bool {
        match &self.capacite_requise {
            None => true,
            Some(c) => capacites.iter().any(|d| d == c),
        }
    }
}

/// Ce qu'il faut pour déclarer une vue.
#[derive(Debug, Clone, Deserialize)]
pub struct NouvelleVue {
    pub sujet_code: String,
    pub genre: String,
    pub cible: String,
    pub cout_rendu: i64,
    pub cout_attention: i64,
    #[serde(default)]
    pub projet_id: Option<i64>,
    #[serde(default)]
    pub capacite_requise: Option<String>,
    #[serde(default)]
    pub moment_opportun: Option<String>,
    #[serde(default)]
    pub condition_opportune: Option<String>,
    #[serde(default)]
    pub sujet_opportun: Option<String>,
    #[serde(default)]
    pub synthese: bool,
    #[serde(default)]
    pub cible_brut: Option<String>,
    /// Vide = `plein`.
    #[serde(default)]
    pub cran: Option<String>,
}

const CHAMPS: &str = "id, uid, sujet_code, genre, cible, cout_rendu, cout_attention, \
     projet_id, NULLIF(capacite_requise, '') AS capacite_requise, \
     NULLIF(moment_opportun, '') AS moment_opportun, \
     NULLIF(condition_opportune, '') AS condition_opportune, \
     NULLIF(sujet_opportun, '') AS sujet_opportun, synthese, \
     NULLIF(cible_brut, '') AS cible_brut, cran, actif";

/// Déclare une vue, ou corrige celle qui porte déjà ce `(sujet, genre, cible,
/// portée)`.
pub async fn declarer(db: &Db, nouvelle: &NouvelleVue) -> AppResult<Vue> {
    let genre = nouvelle.genre.trim();
    let cible = nouvelle.cible.trim();

    // 1. Le sujet doit exister. C'est le refus qui compte : sans lui, une faute
    //    de frappe produit une vue qui ne montre rien, silencieusement.
    let sujet = sujet::exiger(db, &nouvelle.sujet_code).await?;

    // 2. Le genre doit être au registre.
    let genres = registre::codes(db, REGISTRE_GENRE).await?;
    if !genres.iter().any(|g| g == genre) {
        return Err(anyhow::anyhow!(
            "genre de vue inconnu : « {genre} ». Genres connus : {}. Un genre \
             s'ajoute au registre « {REGISTRE_GENRE} »",
            genres.join(", ")
        )
        .into());
    }

    if cible.is_empty() {
        return Err(anyhow::anyhow!(
            "la vue « {genre} » du sujet « {}» doit nommer sa cible : c'est le seul \
             lien entre ce que le cœur décide et ce que le client rend",
            sujet.code
        )
        .into());
    }

    // 3. Les coûts, vérifiés ici pour le message et dans le schéma pour la
    //    garantie. Un `CHECK` violé dit « constraint failed », ce qui n'aide pas.
    for (nom, valeur) in [
        ("cout_rendu", nouvelle.cout_rendu),
        ("cout_attention", nouvelle.cout_attention),
    ] {
        if !(0..=3).contains(&valeur) {
            return Err(anyhow::anyhow!(
                "{nom} = {valeur} : l'échelle est 0..3 (0 gratuit, 1 négligeable, \
                 2 sensible, 3 cher). C'est la même que celle des voies, et c'est \
                 ce qui permet de les classer avec la même règle"
            )
            .into());
        }
    }

    // 4. L'opportunité, si elle est déclarée, doit être une condition connue —
    //    celle des déclencheurs (S29), pas une seconde à nous.
    if let Some(condition) = nouvelle.condition_opportune.as_deref().map(str::trim) {
        if !condition.is_empty() {
            let connue = crate::declencheur::condition(condition).ok_or_else(|| {
                let codes: Vec<&str> = crate::declencheur::CONDITIONS
                    .iter()
                    .map(|c| c.code)
                    .collect();
                anyhow::Error::msg(format!(
                    "condition d'opportunité inconnue : « {condition} ». Conditions \
                     connues : {}. Le vocabulaire est celui des déclencheurs, et il est \
                     fermé — chacune suppose un évaluateur écrit",
                    codes.join(", ")
                ))
            })?;
            if nouvelle
                .sujet_opportun
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
            {
                return Err(anyhow::anyhow!(
                    "la condition « {condition} » attend un sujet ({}) : sans lui elle \
                     ne désigne rien et serait vraie ou fausse au hasard",
                    connue.sujet
                )
                .into());
            }
        }
    }

    // 5. Le cran, s'il est déclaré, doit être l'un des quatre. Vocabulaire
    //    fermé : un cinquième n'aurait aucun code pour le rendre.
    let cran = match nouvelle.cran.as_deref().map(str::trim) {
        None | Some("") => crate::densite::Cran::Plein,
        Some(code) => crate::densite::Cran::depuis_code(code).ok_or_else(|| {
            let codes: Vec<&str> = crate::densite::Cran::tous()
                .iter()
                .map(|c| c.code())
                .collect();
            anyhow::Error::msg(format!(
                "cran d'affichage inconnu : « {code} ». Les quatre crans sont {} — \
                 et il n'y en a pas de cinquième, parce que chacun suppose un \
                 comportement écrit",
                codes.join(", ")
            ))
        })?,
    };

    // 6. **Toute synthèse mène à sa source** — tâche `intra-arete-vers-le-brut`.
    //
    //    « Une explication est lossy par nature, elle dit moins pour dire mieux.
    //    Si elle ne mène nulle part, le parcours s'arrête là et l'utilisateur
    //    conclut, à tort, que la donnée n'existe pas. Une visualisation sans
    //    retour au brut est donc **pire** qu'un tableau brut, parce qu'elle ment
    //    avec assurance. »
    //
    //    L'arête n'a pas à être visible en permanence ; elle doit **exister**.
    if nouvelle.synthese {
        let brut = nouvelle.cible_brut.as_deref().map(str::trim).unwrap_or("");
        if brut.is_empty() {
            return Err(anyhow::anyhow!(
                "la vue « {cible} » est déclarée comme une synthèse et ne mène nulle \
                 part. Une synthèse dit moins pour dire mieux : sans arête vers sa \
                 forme brute, le parcours s'arrête là et on conclut à tort que la \
                 donnée n'existe pas. Déclarez `cible_brut`"
            )
            .into());
        }
        if brut == cible {
            return Err(anyhow::anyhow!(
                "la vue « {cible} » se désigne elle-même comme sa forme brute : \
                 l'arête ne mène nulle part"
            )
            .into());
        }
        let existe: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM vue WHERE cible = ? AND actif = 1",
        )
        .bind(brut)
        .fetch_one(db)
        .await?;
        if existe == 0 {
            return Err(anyhow::anyhow!(
                "« {cible} » mène à « {brut} », qui n'est déclarée nulle part. Une \
                 arête vers une vue inexistante est pire que pas d'arête : elle \
                 promet un retour à la source qui n'arrivera jamais"
            )
            .into());
        }
    }

    sqlx::query(
        "INSERT INTO vue (uid, sujet_code, genre, cible, cout_rendu, cout_attention, \
                          projet_id, capacite_requise, moment_opportun, \
                          condition_opportune, sujet_opportun, synthese, cible_brut, cran) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(sujet_code, genre, cible, COALESCE(projet_id, 0)) DO UPDATE SET \
           cout_rendu = excluded.cout_rendu, cout_attention = excluded.cout_attention, \
           capacite_requise = excluded.capacite_requise, \
           moment_opportun = excluded.moment_opportun, \
           condition_opportune = excluded.condition_opportune, \
           sujet_opportun = excluded.sujet_opportun, \
           synthese = excluded.synthese, cible_brut = excluded.cible_brut, \
           cran = excluded.cran, \
           actif = 1, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(&sujet.code)
    .bind(genre)
    .bind(cible)
    .bind(nouvelle.cout_rendu)
    .bind(nouvelle.cout_attention)
    .bind(nouvelle.projet_id)
    .bind(nouvelle.capacite_requise.as_deref())
    .bind(nouvelle.moment_opportun.as_deref())
    .bind(nouvelle.condition_opportune.as_deref())
    .bind(nouvelle.sujet_opportun.as_deref())
    .bind(nouvelle.synthese as i64)
    .bind(nouvelle.cible_brut.as_deref())
    .bind(cran.code())
    .execute(db)
    .await?;

    let vue = sqlx::query_as::<_, Vue>(&format!(
        "SELECT {CHAMPS} FROM vue \
         WHERE sujet_code = ? AND genre = ? AND cible = ? \
           AND COALESCE(projet_id, 0) = COALESCE(?, 0)"
    ))
    .bind(&sujet.code)
    .bind(genre)
    .bind(cible)
    .bind(nouvelle.projet_id)
    .fetch_one(db)
    .await?;
    Ok(vue)
}

/// Les vues déclarées pour un sujet, **vues depuis un projet**, après cascade
/// de portées.
///
/// Cascade identique à celle des voies (S23) : les vues du socle et celles du
/// projet sont réunies, puis **à genre égal, celle du projet l'emporte**. Le
/// socle n'est pas effacé — il reste valable pour tous les autres projets.
///
/// « Masquer » n'est pas « passer devant » : une vue de projet d'un **autre**
/// genre s'ajoute simplement, et c'est le coût au moment considéré qui décidera
/// laquelle vient en premier. Aucun ordre n'est appliqué ici : le classement
/// appartient à `intra-ordre-partage`.
pub async fn pour_sujet(db: &Db, projet_id: i64, sujet_code: &str) -> AppResult<Vec<Vue>> {
    let lignes = sqlx::query_as::<_, Vue>(&format!(
        "SELECT {CHAMPS} FROM vue \
         WHERE sujet_code = ? AND actif = 1 AND (projet_id IS NULL OR projet_id = ?) \
         ORDER BY genre, cible"
    ))
    .bind(sujet_code.trim())
    .bind(projet_id)
    .fetch_all(db)
    .await?;

    let genres_du_projet: std::collections::HashSet<&str> = lignes
        .iter()
        .filter(|v| v.projet_id.is_some())
        .map(|v| v.genre.as_str())
        .collect();

    Ok(lignes
        .iter()
        .filter(|v| v.projet_id.is_some() || !genres_du_projet.contains(v.genre.as_str()))
        .cloned()
        .collect())
}

/// Toutes les vues d'un sujet, sans cascade — pour l'écran qui les gère.
pub async fn toutes(db: &Db, sujet_code: &str) -> AppResult<Vec<Vue>> {
    let lignes = sqlx::query_as::<_, Vue>(&format!(
        "SELECT {CHAMPS} FROM vue WHERE sujet_code = ? ORDER BY projet_id, genre, cible"
    ))
    .bind(sujet_code.trim())
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/* ── L'ordre, et l'opportunité ───────────────────────────────────────────── */

/// **L'ordre des vues, au moment donné — et il n'est pas écrit ici.**
///
/// Tâche `intra-ordre-partage`. Tout le corps de cette fonction est une
/// délégation à `fournisseur::ordre_couts`, la règle rendue publique en S51 pour
/// classer les façons de retrouver un fichier confié. Ce qui s'ajoute est un
/// départage stable — genre, puis identité — pour que deux vues équivalentes ne
/// changent pas d'ordre d'une résolution à l'autre.
///
/// > « Une règle recopiée diverge, et sa divergence ne se constate que le jour
/// > où deux écrans classent différemment la même chose. »
///
/// Le déterminisme n'est pas un luxe ici : l'idéation exige que le même contexte
/// et les mêmes capacités donnent le même écran, toujours. Un départage
/// instable produirait deux interfaces pour un seul état.
pub fn ordre(moment: Moment, a: &Vue, b: &Vue) -> std::cmp::Ordering {
    crate::fournisseur::ordre_couts(moment.en_arbitrage(), a.couts(), b.couts())
        .then_with(|| richesse(&a.genre).cmp(&richesse(&b.genre)))
        .then_with(|| a.genre.cmp(&b.genre))
        .then_with(|| a.id.cmp(&b.id))
}

/// **L'explication avant le brut** — tâche `intra-preference-explication`.
///
/// « À coût d'attention comparable, faire passer devant la forme qui **en dit le
/// plus** : une explication ou une visualisation plutôt qu'un tableau de valeurs
/// brutes. »
///
/// Ce n'est pas une seconde règle d'ordre : c'est le **départage** appliqué
/// quand `ordre_couts` a rendu `Equal`, c'est-à-dire exactement « à coût
/// comparable ». Il remplace un départage alphabétique par genre, qui était
/// arbitraire — et un départage arbitraire est une décision qu'on prend sans le
/// savoir.
///
/// Plus petit = passe devant.
///
/// La règle n'est tenable que parce que toute synthèse mènera à sa source
/// (`intra-arete-vers-le-brut`) : sans cette garantie, préférer l'explication
/// reviendrait à préférer perdre de l'information.
fn richesse(genre: &str) -> u8 {
    match genre {
        "explication" => 0,
        "visualisation" => 1,
        "tableau" => 2,
        "valeur" => 3,
        "mention" => 4,
        // Un genre inventé au registre se range après les cinq connus plutôt que
        // devant : on ne promeut pas ce qu'on ne sait pas juger.
        _ => 5,
    }
}

/// Classe des vues selon le moment. Fonction **pure** : aucune base, donc
/// testable seule, et impossible à faire dépendre d'un état de passage.
pub fn classer(moment: Moment, vues: &mut [Vue]) {
    vues.sort_by(|a, b| ordre(moment, a, b));
}

/// Pourquoi une vue n'est pas retenue ici et maintenant. `None` = elle l'est.
///
/// C'est une **exclusion**, distincte du classement : une vue chère reste
/// choisissable quand rien de mieux n'existe, une vue inopportune ne l'est pas
/// même seule. Ce qui prend sa place est un cran plus bas de l'échelle de
/// dégradation, jamais du vide — `intra-degradation`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "raison", content = "detail")]
pub enum Ecart {
    /// Le client ne sait pas rendre cette forme.
    CapaciteAbsente(String),
    /// Elle n'a de sens qu'à l'autre moment.
    HorsDeSonMoment(String),
    /// L'état du projet ne la rend pas opportune.
    NonOpportune(String),
}

/// Cette vue est-elle retenue, ici et maintenant ?
///
/// Trois écarts possibles, dans l'ordre du moins cher à constater au plus cher :
/// la capacité ne demande rien, le moment non plus, la condition d'état demande
/// une lecture. Un `?` économisé sur chaque vue compte, puisque la résolution
/// les parcourt toutes.
pub async fn ecart(
    db: &Db,
    projet_id: i64,
    v: &Vue,
    moment: Moment,
    capacites: &[String],
) -> AppResult<Option<Ecart>> {
    if !v.rendable_par(capacites) {
        let requise = v.capacite_requise.clone().unwrap_or_default();
        return Ok(Some(Ecart::CapaciteAbsente(requise)));
    }

    if let Some(declare) = v.moment_opportun.as_deref().and_then(Moment::depuis_code) {
        if declare != moment {
            return Ok(Some(Ecart::HorsDeSonMoment(declare.code().to_string())));
        }
    }

    if let (Some(condition), Some(sujet)) = (
        v.condition_opportune.as_deref(),
        v.sujet_opportun.as_deref(),
    ) {
        // Réutilise l'évaluateur des déclencheurs (S29) : un second se serait
        // mis à diverger sans que rien ne le signale.
        if crate::declencheur::satisfaite(db, projet_id, condition, sujet)
            .await?
            .is_none()
        {
            return Ok(Some(Ecart::NonOpportune(format!(
                "« {condition} » n'est pas vraie pour « {sujet} »"
            ))));
        }
    }

    Ok(None)
}

/// Une vue et, le cas échéant, la raison pour laquelle elle n'est pas retenue.
#[derive(Debug, Clone, Serialize)]
pub struct VueJugee {
    #[serde(flatten)]
    pub vue: Vue,
    /// `None` = retenue. Sinon, pourquoi elle est écartée — jamais masquée.
    pub ecart: Option<Ecart>,
}

/// Les vues d'un sujet, **jugées et classées** pour ce projet à ce moment.
///
/// Rend **toutes** les vues, écartées comprises, avec la raison de chaque écart.
/// Ne pas les rendre reviendrait à masquer, et le masquage est aboli : c'est à
/// la dégradation de décider ce qu'on montre quand la meilleure forme n'est pas
/// disponible, et elle ne peut pas le faire sur une liste amputée.
pub async fn classees(
    db: &Db,
    projet_id: i64,
    sujet_code: &str,
    moment: Moment,
    capacites: &[String],
) -> AppResult<Vec<VueJugee>> {
    let mut vues = pour_sujet(db, projet_id, sujet_code).await?;
    // L'usage constaté corrige le coût d'attention **en mémoire** avant le
    // classement (`intra-vue-mesure`). La déclaration en base ne bouge pas.
    crate::usage::corriger(db, projet_id, &mut vues).await?;
    classer(moment, &mut vues);

    let mut jugees = Vec::with_capacity(vues.len());
    for v in vues {
        let ecart = ecart(db, projet_id, &v, moment, capacites).await?;
        jugees.push(VueJugee { vue: v, ecart });
    }
    Ok(jugees)
}

/// La meilleure vue retenue pour un sujet, s'il en existe une.
///
/// C'est la sortie d'un **nœud OU** du graphe (`intra-graphe-et-ou`), isolée ici
/// parce qu'elle a un sens toute seule et se teste sans graphe.
pub async fn meilleure(
    db: &Db,
    projet_id: i64,
    sujet_code: &str,
    moment: Moment,
    capacites: &[String],
) -> AppResult<Option<Vue>> {
    Ok(classees(db, projet_id, sujet_code, moment, capacites)
        .await?
        .into_iter()
        .find(|j| j.ecart.is_none())
        .map(|j| j.vue))
}

/// Désactive une vue. On ne supprime pas : un usage compté (`intra-vue-mesure`)
/// se rattache à elle, et une ligne disparue laisserait ce compte orphelin.
pub async fn desactiver(db: &Db, uid: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE vue SET actif = 0, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE uid = ?",
    )
    .bind(uid)
    .execute(db)
    .await?;
    Ok(())
}
