//! Le squelette d'un projet ouvert — tâche `intra-trois-niveaux`.
//!
//! « Une seule fenêtre, les **modules graphiques** en navigation basse, les
//! **pages** en badges sous la barre de titre, les **composants** dans la page.
//! Le module est décidé par le contexte global, la page et le composant par le
//! contexte local. »
//!
//! ## Trois niveaux, et pas quatre
//!
//! Ce n'est pas une préférence esthétique :
//!
//! > « Chaque niveau supplémentaire double la distance moyenne à une donnée sans
//! > doubler ce qu'on peut montrer, et l'ajout se fait toujours pour de bonnes
//! > raisons locales. Borner la profondeur par la forme est plus solide que la
//! > borner par la discipline. »
//!
//! Le type [`Squelette`] a donc exactement trois niveaux d'imbrication, et un
//! test structurel refuse le quatrième. Ce qui est borné par la forme n'a pas
//! besoin d'être surveillé.
//!
//! ## L'onglet vide disparaît sans qu'on le traite
//!
//! Une page dont aucun composant ne se résout **n'existe pas** — elle n'est pas
//! rendue vide, elle n'est pas rendue du tout. Un module sans page non plus.
//!
//! C'est la conséquence voulue de la tâche, et elle règle un défaut réel : la
//! moitié des onglets de l'interface actuelle sont vides parce qu'ils sont
//! déclarés en dur dans `pages-projet.ts` sans savoir s'ils ont quelque chose à
//! montrer. Ici la question ne se pose plus — la page naît de son contenu.
//!
//! Attention à la nuance : « aucun composant ne **se résout** » n'est pas
//! « aucun composant n'est **déclaré** ». Un composant dont la meilleure vue est
//! écartée descendra d'un cran plutôt que de disparaître (`intra-degradation`) ;
//! une page ne s'efface que si elle n'a **rien**, pas même une mention.

use serde::Serialize;

use crate::contexte_global::{self, ModuleOrganise};
use crate::contexte_local::{self, Page};
use crate::db::Db;
use crate::densite::{self, Montre, Verdict};
use crate::error::AppResult;
use crate::vue::Moment;

/// Niveau 3 — un composant résolu, prêt à rendre, **au cran qu'il a obtenu**.
pub type ComposantRendu = Montre;

/// Niveau 2 — une page, et ce qu'elle montre.
#[derive(Debug, Clone, Serialize)]
pub struct PageRendue {
    pub code: String,
    pub titre: String,
    pub ordre: i64,
    /// Jamais vide : une page sans composant n'est pas rendue.
    pub composants: Vec<ComposantRendu>,
    /// **L'endroit du reste** (`intra-place-du-reste`) : ce qui est descendu au
    /// cran « mention », avec de quoi l'ouvrir.
    ///
    /// C'est ce qui réconcilie « ne jamais cacher » et « borner la densité ».
    /// Sans lui, les deux règles restent contradictoires et la première perd
    /// toujours.
    pub reste: Vec<ComposantRendu>,
    /// **Les invités** (`intra-module-invite`) : des sujets d'autres modules que
    /// l'orchestrateur a fait venir ici parce qu'un événement l'exigeait. Rendus
    /// en appel à l'action — un invité dit qu'il y a quelque chose à voir
    /// ailleurs, il ne s'installe pas.
    pub invites: Vec<ComposantRendu>,
    /// La charge d'attention effectivement consommée par la page.
    pub charge: i64,
    /// Ce que le budget de densité en dit.
    pub verdict: Verdict,
}

/// Niveau 1 — un module, et ses pages.
#[derive(Debug, Clone, Serialize)]
pub struct ModuleRendu {
    pub code: String,
    pub titre: String,
    pub icone: String,
    /// Le problème qu'il règle mieux qu'ailleurs (`intra-module-admission`).
    /// Rendu au client : c'est ce qu'une infobulle doit pouvoir dire.
    pub probleme: String,
    pub ordre: i64,
    /// Jamais vide : un module sans page n'est pas rendu.
    pub pages: Vec<PageRendue>,
}

/// Le squelette complet d'un projet ouvert.
///
/// **Trois niveaux, et le type le dit** : `modules` → `pages` → `composants`.
/// Il n'y a pas de quatrième champ imbriqué, et un test le vérifie.
#[derive(Debug, Clone, Serialize)]
pub struct Squelette {
    pub projet_id: i64,
    pub moment: String,
    pub modules: Vec<ModuleRendu>,
    /// Les pages qui n'ont rien à montrer, et qui n'apparaissent donc pas.
    ///
    /// Rendu pour que ce soit **constatable** plutôt que mystérieux : une page
    /// déclarée qui n'apparaît pas doit pouvoir être expliquée, sinon on la
    /// redéclare en boucle.
    pub pages_sans_contenu: Vec<String>,
}

/// Assemble le squelette d'un projet, au moment donné.
///
/// Passe systématiquement par la garde (`intra-resolution-gardee`) : c'est la
/// fonction appelée à chaque ouverture d'écran, donc exactement celle qui ne
/// doit jamais repayer une résolution de graphe.
pub async fn assembler(
    db: &Db,
    projet_id: i64,
    moment: Moment,
    capacites: &[String],
) -> AppResult<Squelette> {
    let organisation = contexte_global::du_projet(db, projet_id).await?;
    let mut modules = Vec::new();
    let mut pages_sans_contenu = Vec::new();

    for module in organisation {
        let pages = pages_du_module(
            db,
            projet_id,
            &module,
            moment,
            capacites,
            &mut pages_sans_contenu,
        )
        .await?;

        // Un module sans page n'est pas rendu. Le rendre vide reviendrait à
        // occuper une place en navigation basse pour ne rien montrer.
        if !pages.is_empty() {
            modules.push(ModuleRendu {
                code: module.code,
                titre: module.titre,
                icone: module.icone,
                probleme: module.probleme,
                ordre: module.ordre,
                pages,
            });
        }
    }

    Ok(Squelette {
        projet_id,
        moment: moment.code().to_string(),
        modules,
        pages_sans_contenu,
    })
}

async fn pages_du_module(
    db: &Db,
    projet_id: i64,
    module: &ModuleOrganise,
    moment: Moment,
    capacites: &[String],
    sans_contenu: &mut Vec<String>,
) -> AppResult<Vec<PageRendue>> {
    let mut rendues = Vec::new();

    for page in contexte_local::pages(db, projet_id, &module.code).await? {
        let dense = page_dense(db, projet_id, module, &page, moment, capacites).await?;

        // **L'onglet vide disparaît.** Une page n'existe pas si elle n'a *rien* —
        // pas même une mention. Tant qu'il lui reste quelque chose au plancher,
        // elle vit : c'est la nuance posée en S65, et la dégradation ne doit pas
        // la franchir.
        if dense.montres.is_empty() && dense.reste.is_empty() {
            sans_contenu.push(format!("{}/{}", module.code, page.code));
            continue;
        }

        let invites = invites_de_la_page(db, projet_id, &module.code, &page.code).await?;

        rendues.push(PageRendue {
            code: page.code,
            titre: page.titre,
            ordre: page.ordre,
            invites,
            composants: dense.montres,
            reste: dense.reste,
            charge: dense.charge,
            verdict: dense.verdict,
        });
    }

    Ok(rendues)
}

/// Les invités d'une page, en appel à l'action, avec le « parce que » de
/// l'orchestrateur. Ils ne passent pas par le budget de densité : un signal jugé
/// important par une condition d'état ne doit pas descendre au plancher parce
/// que la page est déjà pleine.
async fn invites_de_la_page(
    db: &Db,
    projet_id: i64,
    module: &str,
    page: &str,
) -> AppResult<Vec<ComposantRendu>> {
    let mut sortie = Vec::new();
    for (inv, regle) in crate::invite::pour_page(db, projet_id, module, page).await? {
        let libelle = crate::sujet::par_code(db, &regle.sujet_code)
            .await?
            .map(|s| s.libelle)
            .unwrap_or_else(|| regle.sujet_code.clone());
        sortie.push(Montre {
            sujet_code: regle.sujet_code.clone(),
            cran: crate::densite::Cran::AppelAAction,
            arbre: None,
            libelle: if regle.libelle.is_empty() { libelle } else { regle.libelle.clone() },
            parce_que: format!("{} (rang {}, {})", inv.parce_que, inv.rang, inv.sujet),
            charge: 0,
        });
    }
    Ok(sortie)
}

/// Applique le budget de densité aux composants déclarés d'une page.
///
/// L'ordre déclaré décide **qui** est mis en avant, le budget décide
/// **combien** — exactement le partage du budget de sollicitations (S40).
async fn page_dense(
    db: &Db,
    projet_id: i64,
    module: &ModuleOrganise,
    page: &Page,
    moment: Moment,
    capacites: &[String],
) -> AppResult<densite::PageDense> {
    let sujets: Vec<String> = contexte_local::composants(db, projet_id, &module.code, &page.code)
        .await?
        .into_iter()
        .map(|c| c.sujet_code)
        .collect();

    densite::appliquer(db, projet_id, &sujets, moment, capacites).await
}

impl Squelette {
    /// La profondeur réelle du squelette, en niveaux effectivement peuplés.
    ///
    /// Sert au test de forme et à la mesure de distance
    /// (`intra-distance-bornee`) : le nombre de gestes qui séparent l'écran
    /// d'ouverture d'un composant est **exactement** cette profondeur moins un.
    pub fn profondeur(&self) -> usize {
        if self.modules.is_empty() {
            return 0;
        }
        let a_des_composants = self
            .modules
            .iter()
            .any(|m| m.pages.iter().any(|p| !p.composants.is_empty()));
        if a_des_composants {
            3
        } else {
            2
        }
    }

    /// Tous les sujets réellement montrés, sans doublon d'ordre.
    pub fn sujets_montres(&self) -> Vec<&str> {
        self.modules
            .iter()
            .flat_map(|m| m.pages.iter())
            .flat_map(|p| p.composants.iter())
            .map(|c| c.sujet_code.as_str())
            .collect()
    }

    /// **Tous les sujets déclarés sont atteignables** : montrés ou au moins
    /// mentionnés, jamais absents.
    ///
    /// C'est la vérification que « le système ne cache jamais rien » demande, et
    /// elle porte sur le résultat plutôt que sur l'intention.
    pub fn sujets_atteignables(&self) -> Vec<&str> {
        self.modules
            .iter()
            .flat_map(|m| m.pages.iter())
            .flat_map(|p| p.composants.iter().chain(p.reste.iter()))
            .map(|c| c.sujet_code.as_str())
            .collect()
    }
}
