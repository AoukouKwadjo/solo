//! La table de routage — tâche d'idéation `archi-arbitrage-table`.
//!
//! « Déclarer pour chaque ingrédient qui sait le livrer et à quel coût — le
//! magasin, un adaptateur, une question posée, ou la puissance de calcul. »
//!
//! ## Le coût n'est pas un nombre
//!
//! Deux grandeurs, sur la même échelle 0..3, **jamais additionnées** :
//!
//! - le **coût machine** se paie en temps et en ressources ;
//! - le **coût d'attention** se paie en interruptions — la seule ressource dont
//!   ce projet n'a qu'un exemplaire, puisqu'il n'a qu'un développeur.
//!
//! Les additionner reviendrait à dire qu'une seconde de calcul vaut une question
//! posée à quelqu'un. C'est faux dans les deux sens, et c'est l'erreur que
//! l'idéation avait écrite puis prévu de corriger (`archi-cout-attention`) : sa
//! première table rangeait l'utilisateur juste avant le calcul, donc le traitait
//! comme presque gratuit. Un test vérifie ici qu'aucune somme ne pourrait
//! reproduire l'ordre obtenu.
//!
//! ## L'ordre s'inverse selon le moment (`archi-cout-attention`, S19)
//!
//! Deux dimensions ne suffisaient pas : encore fallait-il dire **laquelle
//! domine, et quand**. C'est le rôle de [`Moment`] —
//!
//! | | ce qui domine | pourquoi |
//! |---|---|---|
//! | **repos** | le coût machine | la question arrive pendant qu'on regardait déjà l'écran |
//! | **exécution** | le coût d'attention | interrompre oblige à revenir, se resituer, reprendre |
//!
//! Deux voies peuvent donc changer d'ordre entre les deux moments, sans qu'aucun
//! coût n'ait bougé. C'est exactement l'attendu de l'idéation.
//!
//! ## Ce que ce module ne fait pas
//!
//! Il **route**, il ne sollicite pas. Exécuter un `calcul` suppose le registre
//! fermé de verbes, poser une `question` suppose les champs de sollicitation
//! (`archi-champs-sollicitation`). Ce qui existe ici : **qui pourrait livrer
//! quoi, dans quel ordre, à ce moment-là, et pourquoi**.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Nom du registre qui porte les genres de fournisseurs.
pub const REGISTRE_GENRE: &str = "genre-fournisseur";

/// Échelle de coût, commune aux deux dimensions.
pub const COUT_MAX: i64 = 3;

/// Une voie déclarée pour obtenir un concept.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Fournisseur {
    pub id: i64,
    pub uid: String,
    pub concept: String,
    pub genre: String,
    /// Ce que le genre désigne (code de recette, nom d'adaptateur, libellé de
    /// question). Opaque au cœur : seul celui qui l'a écrit sait le relire.
    pub cible: Option<String>,
    pub cout_machine: i64,
    pub cout_attention: i64,
    pub actif: i64,
    // ── Champs déclarés d'une sollicitation (`archi-champs-sollicitation`) ──
    /// « Pas maintenant » est-il acceptable ? Vrai par défaut.
    pub reportable: i64,
    /// Peut voyager avec les autres manques de la même recette. Vrai par défaut.
    pub regroupable: i64,
    /// Moment où la demande est opportune ; `None` = n'importe lequel.
    pub moment_opportun: Option<String>,
    /// Ce qui suivra est-il défaisable ? Faux par défaut — on ne suppose jamais
    /// qu'une action s'annule.
    pub reversible: i64,
    /// Portée (`archi-portee-cascade`) : `None` = déclaration du socle, valable
    /// partout ; sinon la voie n'existe que pour ce projet, et **masque** celle
    /// du socle de même genre.
    pub projet_id: Option<i64>,
}

/// Ce qu'il faut fournir pour déclarer une voie.
#[derive(Debug, Clone, Deserialize)]
pub struct NouveauFournisseur {
    pub concept: String,
    pub genre: String,
    #[serde(default)]
    pub cible: Option<String>,
    /// Obligatoires, et c'est le sujet : laisser un coût par défaut reviendrait
    /// à ne pas décider ce que la chose coûte, dans la table faite pour ça.
    pub cout_machine: i64,
    pub cout_attention: i64,
    /// Les quatre drapeaux. Absents = les valeurs les moins présomptueuses :
    /// reporter est permis, regrouper est permis, tout moment convient, et rien
    /// n'est supposé réversible.
    #[serde(default = "vrai")]
    pub reportable: bool,
    #[serde(default = "vrai")]
    pub regroupable: bool,
    #[serde(default)]
    pub moment_opportun: Option<Moment>,
    #[serde(default)]
    pub reversible: bool,
}

fn vrai() -> bool {
    true
}

/// Déclare (ou corrige) une voie d'obtention.
///
/// Trois refus à l'écriture : concept non déclaré, genre inconnu, coût hors
/// échelle. Aucun n'est une surprise d'exécution.
pub async fn declarer(db: &Db, nouveau: &NouveauFournisseur) -> AppResult<Fournisseur> {
    declarer_pour(db, nouveau, None).await
}

/// Déclare une voie **dans une portée** : `None` = le socle (valable partout),
/// `Some(projet)` = cette voie n'existe que pour ce projet et prime sur celle du
/// socle. C'est ce qui permet de surcharger **sans remplacer**.
pub async fn declarer_pour(
    db: &Db,
    nouveau: &NouveauFournisseur,
    portee: Option<i64>,
) -> AppResult<Fournisseur> {
    let concept = nouveau.concept.trim();
    crate::concept::exiger(db, &[concept]).await?;

    let genre = nouveau.genre.trim();
    let genres = crate::registre::codes(db, REGISTRE_GENRE).await?;
    if !genres.iter().any(|g| g == genre) {
        return Err(anyhow::anyhow!(
            "genre de fournisseur inconnu : « {genre} ». Genres déclarés : {}.",
            genres.join(", ")
        )
        .into());
    }

    for (nom, valeur) in [
        ("machine", nouveau.cout_machine),
        ("attention", nouveau.cout_attention),
    ] {
        if !(0..=COUT_MAX).contains(&valeur) {
            return Err(anyhow::anyhow!(
                "coût {nom} hors échelle : {valeur}. Attendu 0..{COUT_MAX} \
                 (0 = gratuit, 1 = négligeable, 2 = sensible, 3 = cher)."
            )
            .into());
        }
    }

    let cible = nouveau.cible.as_deref().map(str::trim);
    sqlx::query(
        "INSERT INTO fournisseur (uid, concept, genre, cible, cout_machine, cout_attention, \
                                  reportable, regroupable, moment_opportun, reversible, \
                                  projet_id) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(concept, genre, COALESCE(cible, ''), COALESCE(projet_id, 0)) DO UPDATE SET \
           cout_machine = excluded.cout_machine, cout_attention = excluded.cout_attention, \
           reportable = excluded.reportable, regroupable = excluded.regroupable, \
           moment_opportun = excluded.moment_opportun, reversible = excluded.reversible, \
           actif = 1, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(concept)
    .bind(genre)
    .bind(cible.unwrap_or_default())
    .bind(nouveau.cout_machine)
    .bind(nouveau.cout_attention)
    .bind(i64::from(nouveau.reportable))
    .bind(i64::from(nouveau.regroupable))
    .bind(nouveau.moment_opportun.map(|m| m.code()))
    .bind(i64::from(nouveau.reversible))
    .bind(portee)
    .execute(db)
    .await?;

    let ligne = sqlx::query_as::<_, Fournisseur>(
        "SELECT id, uid, concept, genre, NULLIF(cible, '') AS cible, \
                cout_machine, cout_attention, actif, \n                reportable, regroupable, moment_opportun, reversible, projet_id \
         FROM fournisseur WHERE concept = ? AND genre = ? AND cible = ? \
           AND COALESCE(projet_id, 0) = COALESCE(?, 0)",
    )
    .bind(concept)
    .bind(genre)
    .bind(cible.unwrap_or_default())
    .bind(portee)
    .fetch_one(db)
    .await?;

    // Une voie « recette » ajoute une **arête** au graphe de composition : elle
    // peut donc créer un cycle ou allonger une chaîne à laquelle personne ne
    // pensait (`archi-escalier-garde`). On vérifie tout le graphe, et on défait
    // si ça ne passe pas — une seule ligne à remettre en place, contrairement à
    // une recette entière.
    if genre == "recette" {
        if let Err(refus) = crate::composition::exiger_toutes_bornees(db).await {
            sqlx::query("DELETE FROM fournisseur WHERE id = ?")
                .bind(ligne.id)
                .execute(db)
                .await?;
            return Err(refus);
        }
    }
    Ok(ligne)
}

/// Retire une voie (désactivation : une déclaration peut encore s'y référer).
pub async fn retirer(db: &Db, id: i64) -> AppResult<()> {
    sqlx::query(
        "UPDATE fournisseur SET actif = 0, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE id = ?",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

/// Toutes les voies déclarées, ordonnées comme l'arbitrage les prendrait.
pub async fn lister(db: &Db) -> AppResult<Vec<Fournisseur>> {
    let mut lignes = sqlx::query_as::<_, Fournisseur>(
        "SELECT id, uid, concept, genre, NULLIF(cible, '') AS cible, \
                cout_machine, cout_attention, actif, \n                reportable, regroupable, moment_opportun, reversible, projet_id \
         FROM fournisseur WHERE actif = 1 ORDER BY concept",
    )
    .fetch_all(db)
    .await?;
    lignes.sort_by(|a, b| {
        a.concept
            .cmp(&b.concept)
            .then_with(|| ordre(Moment::default(), a, b))
    });
    Ok(lignes)
}

/// Quand la question se pose — tâche d'idéation `archi-cout-attention`.
///
/// La priorité relative des deux coûts **s'inverse** selon ce champ, et c'est
/// tout l'objet de la tâche : sans lui, le moteur classe l'utilisateur comme une
/// ressource presque gratuite et préfère toujours interrompre plutôt que
/// calculer. L'outil devient épuisant, et aucun test fonctionnel ne le signale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Moment {
    /// Personne n'est en train de faire autre chose. Demander coûte peu : la
    /// question arrive pendant qu'on regardait déjà l'écran, et la réponse vaut
    /// mieux qu'une valeur devinée. Le temps machine, lui, se paie plein pot.
    #[default]
    Repos,
    /// Une opération est en cours. Interrompre coûte cher — il faudrait revenir,
    /// se resituer, reprendre — pendant que le calcul, lui, ne dérange personne.
    Execution,
}

impl Moment {
    /// Code stocké en base et échangé avec le client.
    pub fn code(self) -> &'static str {
        match self {
            Moment::Repos => "repos",
            Moment::Execution => "execution",
        }
    }

    /// Relit un code. Une valeur inconnue vaut « n'importe quel moment » plutôt
    /// que d'échouer : un moment mal orthographié ne doit pas faire disparaître
    /// une voie, il doit la rendre disponible partout.
    pub fn depuis_code(code: &str) -> Option<Self> {
        match code.trim() {
            "repos" => Some(Moment::Repos),
            "execution" => Some(Moment::Execution),
            _ => None,
        }
    }
}

/// **L'ordre de sollicitation**, au moment donné.
///
/// Les deux coûts ne sont jamais additionnés : on compare la dimension qui
/// domine **à ce moment-là**, et l'autre ne sert qu'à départager. Puis un
/// départage stable par genre et par identité — deux voies équivalentes ne
/// doivent pas changer d'ordre d'une exécution à l'autre, sinon la décision
/// cesse d'être reproductible.
/// `pub(crate)` depuis S38 : `mesure` reclasse les mêmes voies après avoir
/// remplacé les coûts supposés par les coûts constatés. L'ordre doit rester
/// **le même**, sinon la mesure changerait deux choses à la fois.
pub(crate) fn ordre(moment: Moment, a: &Fournisseur, b: &Fournisseur) -> std::cmp::Ordering {
    ordre_couts(
        moment,
        (a.cout_machine, a.cout_attention),
        (b.cout_machine, b.cout_attention),
    )
    .then_with(|| a.genre.cmp(&b.genre))
    .then_with(|| a.id.cmp(&b.id))
}

/// **La règle d'ordre, en un seul exemplaire.**
///
/// Publique depuis S51 : les solutions proposées pour retrouver un fichier
/// confié se classent de la même façon, et une seconde copie de cette règle
/// divergerait — c'est la leçon de `archi-orchestrateur-journal` (S46).
///
/// Les deux coûts ne sont jamais additionnés : on compare la dimension qui
/// domine **à ce moment-là**, l'autre ne sert qu'à départager.
pub fn ordre_couts(
    moment: Moment,
    a: (i64, i64),
    b: (i64, i64),
) -> std::cmp::Ordering {
    let (am, aa) = a;
    let (bm, ba) = b;
    let (premier, second) = match moment {
        // Au repos : ce qui compte, c'est le temps machine.
        Moment::Repos => (am.cmp(&bm), aa.cmp(&ba)),
        // En exécution : ce qui compte, c'est de ne pas interrompre.
        Moment::Execution => (aa.cmp(&ba), am.cmp(&bm)),
    };
    premier.then(second)
}

/// Les voies déclarées pour un concept **vues depuis un projet**, dans l'ordre
/// de sollicitation du moment.
///
/// Cascade de portées (`archi-portee-cascade`) : les voies du socle et celles du
/// projet sont réunies, puis, **à genre égal, celle du projet l'emporte**. Le
/// socle n'est pas remplacé — il reste valable pour tous les autres projets.
///
/// « Masquer » n'est pas « passer devant » : une voie de projet d'un **autre**
/// genre s'ajoute simplement, et c'est le coût au moment considéré qui décide
/// laquelle vient en premier (S17/S19).
pub async fn pour(
    db: &Db,
    projet_id: i64,
    concept: &str,
    moment: Moment,
) -> AppResult<Vec<Fournisseur>> {
    let lignes = sqlx::query_as::<_, Fournisseur>(
        "SELECT id, uid, concept, genre, NULLIF(cible, '') AS cible, \
                cout_machine, cout_attention, actif, \n                reportable, regroupable, moment_opportun, reversible, projet_id \
         FROM fournisseur WHERE concept = ? AND actif = 1 \
           AND (projet_id IS NULL OR projet_id = ?)",
    )
    .bind(concept.trim())
    .bind(projet_id)
    .fetch_all(db)
    .await?;

    // Surcharge : une voie de projet masque celle du socle **de même genre**.
    // Le genre, et non (genre, cible) : la cible d'une question est sa
    // formulation, et reformuler est justement la raison la plus courante de
    // surcharger. Deux voies de genres différents, elles, coexistent — c'est
    // ensuite le coût et le moment qui les départagent, pas la portée.
    // On ne supprime rien : on choisit.
    let surcharges: std::collections::HashSet<&str> = lignes
        .iter()
        .filter(|f| f.projet_id.is_some())
        .map(|f| f.genre.as_str())
        .collect();
    let mut retenues: Vec<Fournisseur> = lignes
        .iter()
        .filter(|f| f.projet_id.is_some() || !surcharges.contains(f.genre.as_str()))
        .cloned()
        .collect();

    retenues.sort_by(|a, b| ordre(moment, a, b));
    Ok(retenues)
}

/// Ce qu'il faudrait faire pour un ingrédient manquant.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Piste {
    pub concept: String,
    /// Déjà connu : rien à faire, et surtout rien à repayer.
    pub connu: bool,
    /// Les voies, dans l'ordre. Vide **et** inconnu = impasse déclarée.
    pub voies: Vec<Fournisseur>,
    /// Si une voie est une **recette**, ce qu'il faudrait pour *elle*
    /// (`archi-recette-fournisseur`). C'est toute la réutilisation : le
    /// demandeur ignore s'il obtiendra une valeur stockée, une recette, une
    /// question ou un calcul.
    pub sous_plan: Option<Box<Plan>>,
}

/// Profondeur maximale de composition.
///
/// L'idéation la borne pour deux raisons (`archi-escalier-garde`) : la
/// profondeur **multiplie le coût** — trois étages à trois ingrédients font
/// vingt-sept résolutions — et elle rend le diagnostic impraticable. Une chaîne
/// trop longue signale presque toujours une recette qui fait deux choses au lieu
/// d'une.
pub const PROFONDEUR_MAX: usize = 3;

/// Nombre maximum d'ingrédients qu'**une seule demande** peut résoudre, toutes
/// profondeurs et largeurs confondues — tâche `archi-borne-resolution`.
///
/// La garde de profondeur (S25) ne borne qu'une dimension : *« trois étages à
/// trois ingrédients autorisent jusqu'à vingt-sept résolutions, dont chacune
/// peut solliciter un fournisseur coûteux »*. Douze est un plafond, pas un
/// objectif : un plan qui le touche décrit presque toujours une recette qui en
/// fait trop.
pub const RESOLUTIONS_MAX: usize = 12;

/// Ce qui manque à une recette, et par où l'obtenir.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Plan {
    pub recette: String,
    pub produit: String,
    pub prete: bool,
    /// Le moment auquel ce plan a été établi. Porté par le plan pour que ce qui
    /// s'en sert (les sollicitations) ne puisse pas en supposer un autre.
    pub moment: Moment,
    /// Une piste par ingrédient manquant (requis d'abord, puis facultatifs).
    pub pistes: Vec<Piste>,
    /// La composition a été arrêtée avant d'avoir tout déplié. Dit
    /// **explicitement**, parce qu'un plan tronqué en silence se lit comme un
    /// plan complet.
    #[serde(default)]
    pub tronque: bool,
    /// **Pourquoi** il est tronqué : profondeur, cycle, ou borne de résolutions
    /// atteinte. Un plan tronqué sans raison laisse chercher.
    #[serde(default)]
    pub raison_troncature: Option<String>,
    /// Nombre d'ingrédients **résolus** pour établir ce plan, sous-plans
    /// compris (`archi-borne-resolution`). Publié : c'est ce qui rend la borne
    /// vérifiable, et la largeur observable.
    #[serde(default)]
    pub resolutions: usize,
    /// Ingrédients manquants qu'aucune voie déclarée ne sait livrer. C'est le
    /// seul cas où l'outil doit rendre la main — et il le dit.
    pub impasses: Vec<String>,
}

/// **Le plan** : ce qui manque à une recette pour ce projet, et par où l'obtenir.
///
/// Rien n'est exécuté, rien n'est demandé : le plan est un constat de plus, et
/// c'est ce qui permet de l'afficher, de le comparer et de le tester avant que
/// quoi que ce soit ne se déclenche.
pub async fn plan(
    db: &Db,
    projet_id: i64,
    code_recette: &str,
    moment: Moment,
) -> AppResult<Plan> {
    plan_compose(db, projet_id, code_recette, moment, Vec::new(), RESOLUTIONS_MAX).await
}

/// Le plan, en dépliant les recettes qui produisent ce qui manque.
///
/// `chemin` porte les recettes déjà traversées : c'est ce qui permet de refuser
/// un cycle (« A a besoin de B, qui a besoin de A ») sans le découvrir en
/// tournant indéfiniment.
fn plan_compose<'a>(
    db: &'a Db,
    projet_id: i64,
    code_recette: &'a str,
    moment: Moment,
    chemin: Vec<String>,
    budget: usize,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = AppResult<Plan>> + Send + 'a>> {
    Box::pin(async move {
        let etat = crate::recette::etat(db, projet_id, code_recette).await?;
        let mut tronque = false;
        let mut raison: Option<String> = None;
        let mut resolutions = 0usize;

        // L'actionnable d'abord : ce qui empêche, puis ce qui appauvrit, puis ce
        // qui est déjà su. Un plan qui commence par ce qu'il n'y a pas à faire se
        // lit mal.
        let mut pistes = Vec::new();
        let mut impasses = Vec::new();
        for concept in etat.manquants.iter().chain(etat.manquants_facultatifs.iter()) {
            // La borne s'applique **en largeur comme en profondeur** : chaque
            // ingrédient résolu consomme du budget, où qu'il se trouve dans
            // l'arbre. C'est ce que la garde de profondeur ne pouvait pas voir.
            if resolutions >= budget {
                tronque = true;
                raison.get_or_insert_with(|| {
                    format!(
                        "borne de résolutions atteinte ({RESOLUTIONS_MAX}) : la demande                          engage trop de travail pour une seule fois"
                    )
                });
                break;
            }
            resolutions += 1;
            let voies = pour(db, projet_id, concept, moment).await?;
            if voies.is_empty() {
                impasses.push(concept.clone());
            }

            // Composition : une recette est un fournisseur comme un autre.
            // On déplie la **première** voie de genre `recette` — celle que
            // l'arbitrage prendrait — et pas toutes : déplier des voies qu'on ne
            // prendra pas multiplierait le coût pour rien.
            let mut sous_plan = None;
            if let Some(voie) = voies.iter().find(|v| v.genre == "recette") {
                if let Some(cible) = voie.cible.as_deref() {
                    if chemin.iter().any(|c| c == cible) {
                        tronque = true;
                        raison.get_or_insert_with(|| {
                            format!("cycle de composition sur « {cible} »")
                        });
                    } else if chemin.len() >= PROFONDEUR_MAX {
                        tronque = true;
                        raison.get_or_insert_with(|| {
                            format!("profondeur maximale atteinte ({PROFONDEUR_MAX} étages)")
                        });
                    } else if crate::recette::obtenir(db, cible).await?.is_some() {
                        let mut suite = chemin.clone();
                        suite.push(code_recette.to_string());
                        let reste = budget.saturating_sub(resolutions);
                        let sous =
                            plan_compose(db, projet_id, cible, moment, suite, reste).await?;
                        resolutions += sous.resolutions;
                        tronque = tronque || sous.tronque;
                        if raison.is_none() {
                            raison = sous.raison_troncature.clone();
                        }
                        sous_plan = Some(Box::new(sous));
                    }
                }
            }

            pistes.push(Piste {
                concept: concept.clone(),
                connu: false,
                voies,
                sous_plan,
            });
        }
        for concept in &etat.presents {
            // Déjà connu : aucune voie n'est proposée, et c'est le sens même de
            // « ne jamais repayer deux fois ».
            pistes.push(Piste {
                concept: concept.clone(),
                connu: true,
                voies: Vec::new(),
                sous_plan: None,
            });
        }

        Ok(Plan {
            recette: etat.recette,
            produit: etat.produit,
            prete: etat.prete,
            moment,
            pistes,
            impasses,
            tronque,
            raison_troncature: raison,
            resolutions,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voie(genre: &str, cout_machine: i64, cout_attention: i64, id: i64) -> Fournisseur {
        Fournisseur {
            id,
            uid: format!("u{id}"),
            concept: "x".into(),
            genre: genre.into(),
            cible: None,
            cout_machine,
            cout_attention,
            actif: 1,
            reportable: 1,
            regroupable: 1,
            moment_opportun: None,
            reversible: 0,
            projet_id: None,
        }
    }

    /// La propriété qui distingue deux dimensions d'un total : il existe des cas
    /// où **aucune somme** ne reproduirait l'ordre obtenu.
    #[test]
    fn l_ordre_n_est_pas_celui_d_une_somme() {
        // Somme égale (3 et 3), et pourtant un ordre net : le calcul passe
        // devant la question, parce qu'il n'interrompt personne.
        let calcul = voie("calcul", 3, 0, 1);
        let question = voie("question", 0, 3, 2);
        assert_eq!(
            ordre(Moment::Execution, &calcul, &question),
            std::cmp::Ordering::Less
        );

        // Et la question reste derrière même quand sa somme est plus faible :
        // 0+1 contre 2+0, l'attention l'emporte sur le total.
        let question_legere = voie("question", 0, 1, 3);
        let calcul_lourd = voie("calcul", 2, 0, 4);
        assert_eq!(
            ordre(Moment::Execution, &calcul_lourd, &question_legere),
            std::cmp::Ordering::Less
        );
        // …et au repos, l'ordre s'inverse : la question redevient préférable.
        assert_eq!(
            ordre(Moment::Repos, &calcul_lourd, &question_legere),
            std::cmp::Ordering::Greater
        );
    }

    #[test]
    fn deux_voies_equivalentes_gardent_un_ordre_stable() {
        let a = voie("calcul", 1, 0, 7);
        let b = voie("calcul", 1, 0, 9);
        assert_eq!(ordre(Moment::Repos, &a, &b), std::cmp::Ordering::Less);
        assert_eq!(ordre(Moment::Repos, &b, &a), std::cmp::Ordering::Greater);
    }
}
