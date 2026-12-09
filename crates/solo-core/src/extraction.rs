//! Ce qui voyage, et ce qui ne voyage pas — tâche `archi-sync-extraction`.
//!
//! « Distinguer le **durable** du **dérivé** et du **confidentiel**. Les secrets
//! ne sortent pas de leur machine, les binaires ne circulent pas, ce qui se
//! recalcule ne se transporte pas. **Réduire le périmètre avant de résoudre le
//! problème.** »
//!
//! ## Pourquoi c'est la première tâche de la synchronisation
//!
//! Toute la difficulté d'une synchronisation vient de ce qu'elle transporte.
//! Décider *avant* ce qui n'a rien à faire dans le canal enlève d'un coup les
//! cas les plus pénibles : les conflits sur des valeurs recalculables, le volume
//! des binaires, et le risque qu'un secret parte sur le réseau. Aucune des trois
//! tâches suivantes n'aura à les traiter.
//!
//! ## Quatre natures, alors que le titre en annonce trois
//!
//! Le titre de la tâche distingue durable / dérivé / confidentiel ; son corps
//! énonce **trois interdits** qui n'ont pas la même cause. Un binaire n'est ni
//! dérivé (il ne se recalcule pas) ni confidentiel (ce n'est pas un secret) : le
//! ranger dans l'une ou l'autre catégorie serait un mensonge commode. D'où
//! [`Nature::Binaire`], dont l'issue est la même — il ne circule pas — mais dont
//! la raison est propre. L'idéation prévoit d'ailleurs sa route : les fichiers
//! confiés vont dans `.solo/assets/` et sont poussés **au dépôt git**, pas dans
//! ce canal.
//!
//! ## Le classement est dans le code, et fermé
//!
//! Comme les verbes (S18) et les classes d'opération (S34), et pour la même
//! raison, en plus grave : `registre_entree` s'écrit à chaud. Si le classement
//! des tables y vivait, une ligne insérée en base ferait sortir le coffre-fort
//! de la machine. Le vocabulaire est donc un `const` du binaire, et il n'y a
//! **aucune fonction pour l'élargir**.
//!
//! Ce qui reste ouvert va dans le seul sens sûr : le registre
//! [`REGISTRE_TYPE_CONFIDENTIEL`] permet d'**exclure** des types d'éléments
//! supplémentaires. Il ne peut rien faire voyager qui ne voyageait pas.

use serde::Serialize;

use crate::db::Db;
use crate::error::AppResult;
use crate::magasin::{ElementCanonique, FiltreElements, Magasin};

/// Registre (ouvert, en base) des `type_code` d'éléments qui ne doivent pas
/// sortir de la machine. **Il ne sait qu'exclure.**
pub const REGISTRE_TYPE_CONFIDENTIEL: &str = "type-confidentiel";

/// Ce qu'une donnée est, du point de vue du canal de synchronisation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Nature {
    /// Ce qui a été décidé, saisi ou ingéré, et qui ne se retrouve pas tout
    /// seul. **La seule nature qui voyage.**
    Durable,
    /// Se recalcule à l'arrivée, ou ne décrit que la machine qui l'a produit.
    /// Le transporter ne ferait qu'inventer des conflits sur des valeurs que
    /// personne n'a décidées.
    Derive,
    /// Ne sort pas de sa machine. Jamais, quel que soit le canal.
    Confidentiel,
    /// Ni dérivé ni secret : lourd. Sa route est le dépôt git, pas ce canal.
    Binaire,
}

impl Nature {
    /// La seule question qui compte.
    pub fn voyage(self) -> bool {
        matches!(self, Nature::Durable)
    }
}

/// Une table et sa nature, avec la raison — qui vaut autant que le classement :
/// c'est elle qu'on relira quand quelqu'un voudra changer d'avis.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Classement {
    pub table: &'static str,
    pub nature: Nature,
    pub parce_que: &'static str,
}

const fn c(table: &'static str, nature: Nature, parce_que: &'static str) -> Classement {
    Classement {
        table,
        nature,
        parce_que,
    }
}

/// **Le classement, table par table.** Fermé, ordonné par nature puis par nom.
///
/// Un test vérifie que **toute table du schéma y figure** : ajouter une table
/// sans décider si elle voyage devient impossible sans faire rougir la suite.
/// C'est le seul mécanisme qui empêche ce classement de vieillir.
pub const CLASSEMENT: &[Classement] = &[
    // ── Confidentiel : ne sort pas de la machine ────────────────────────────
    c(
        "vault_secret",
        Nature::Confidentiel,
        "les secrets chiffrés eux-mêmes. La clé maître vit dans le keyring de \
         cette machine-ci : les transporter ne les rendrait même pas lisibles ailleurs, \
         seulement exposés (security.md §1 et §3)",
    ),
    c(
        "credential",
        Nature::Confidentiel,
        "les références de credentials nomment des serveurs, des comptes et des \
         services. La valeur est ailleurs, mais l'inventaire d'une infrastructure \
         est déjà un renseignement",
    ),
    c(
        "appareil",
        Nature::Confidentiel,
        "les appareils autorisés à joindre CETTE machine, et l'empreinte de leur          jeton. Une autre machine n'a rien à en faire, et l'inventaire des          téléphones qui ouvrent l'agent est un renseignement (security.md §8)",
    ),
    c(
        "appareil_projet",
        Nature::Confidentiel,
        "quels téléphones ont ouvert quels projets, et quand : un relevé          d'activité des appareils de CETTE machine. Il ne décrit rien d'un projet          qu'une autre machine aurait à savoir (security.md §8)",
    ),
    // ── Binaire : lourd, et sa route est le dépôt ───────────────────────────
    c(
        "media",
        Nature::Binaire,
        "des octets encodés, parfois lourds. L'idéation leur donne une autre route : \
         `.solo/assets/` poussé au dépôt git, un seul état, jamais de binaire dans \
         la connaissance",
    ),
    // ── Dérivé : se recalcule, ou ne décrit que sa machine ──────────────────
    c(
        "abonne",
        Nature::Derive,
        "un curseur de lecture ne décrit que le lecteur local (S45). Le transporter \
         ferait croire à une autre machine qu'elle a déjà traité ce qu'elle n'a jamais vu",
    ),
    c(
        "action_deportee",
        Nature::Derive,
        "elle ne voyage pas par **ce** canal : le déport a le sien (S48). La répliquer \
         par la synchronisation la ferait exécuter deux fois",
    ),
    c(
        "agent_connu",
        Nature::Derive,
        "qui est joignable **d'ici** ne dit rien de qui est joignable d'ailleurs (S48). \
         Un `dernier_contact` transporté ferait déclarer joignable un agent qu'on n'a \
         jamais vu",
    ),
    c(
        "commande_en_attente",
        Nature::Derive,
        "un geste proposé par un appareil **à cette machine-ci**, qui attend qu'on le          confirme devant elle. Répliqué, il s'exécuterait sur une autre machine que          celle qu'on a voulu piloter — ou deux fois",
    ),
    c(
        "anomalie",
        Nature::Derive,
        "reconstituée à chaque ingestion (S10) : la transporter ferait discuter deux \
         machines d'un constat qu'aucune n'a décidé",
    ),
    c(
        "app_installation",
        Nature::Derive,
        "ce qui est installé **ici**. Une autre machine a d'autres installations, et \
         c'est normal",
    ),
    c(
        "bd_audit_snapshot",
        Nature::Derive,
        "une capture de schéma se refait en réauditant la base — et elle contient de \
         quoi décrire une infrastructure",
    ),
    c(
        "execution",
        Nature::Derive,
        "le compte rendu d'une tentative **ici** (S47) : ce qui a été obtenu voyage \
         déjà par la mémoire, et l'échec d'une machine ne dit rien de ce qu'une autre \
         saurait faire",
    ),
    c(
        "resolution",
        Nature::Derive,
        "un arbre déjà calculé, gardé pour ne pas le repayer (`intra-resolution-gardee`). \
         Il se refait à partir des déclarations, qui voyagent, elles",
    ),
    c(
        "invitation",
        Nature::Derive,
        "un dépôt de l'orchestrateur (`intra-module-invite`), reconstitué par le journal \
         comme `reaction` : le transporter le ferait déposer deux fois",
    ),
    c(
        "usage",
        Nature::Derive,
        "trois compteurs par déclaration (`intra-observation-usage`) : ce qu'on regarde \
         **ici** ne dit pas ce qu'on regarde ailleurs, comme `mesure`",
    ),
    c(
        "horloge",
        Nature::Derive,
        "l'identité d'un magasin et les rangs qu'il a lus ne décrivent que lui. La \
         transporter donnerait **deux magasins de même nom**, et la comparaison par \
         inclusion (S43) deviendrait fausse dans les deux sens",
    ),
    c(
        "ingestion",
        Nature::Derive,
        "trace d'audit locale. Ce qui compte a déjà été structuré en \
         `element_connaissance` ; la charge brute, elle, peut contenir n'importe quoi — \
         y compris ce qu'on n'a pas voulu envoyer",
    ),
    c(
        "journal",
        Nature::Derive,
        "**propre au magasin** (S36) : chaque magasin tient le sien, avec son propre \
         rang monotone. C'est le véhicule de la synchronisation, pas sa cargaison",
    ),
    c(
        "mesure",
        Nature::Derive,
        "les nombres d'une machine ne décrivent pas une autre (S38). Transporter des \
         durées mesurées ailleurs corromprait l'arbitrage local",
    ),
    c(
        "observation",
        Nature::Derive,
        "recalculée par `auditer` (S27, S39) à partir des déclarations, qui voyagent \
         déjà",
    ),
    c(
        "reaction",
        Nature::Derive,
        "une file d'attente locale (S46). L'autre machine a son propre journal et \
         refera ses propres réactions : transporter celles-ci les ferait exécuter deux fois",
    ),
    // ── Durable : ce qui voyage ─────────────────────────────────────────────
    c("alias", Nature::Durable, "le code lisible attribué à l'entrée (S9)"),
    c("app", Nature::Durable, "le catalogue d'outils, indépendant des machines"),
    c(
        "asset",
        Nature::Durable,
        "la **référence** d'un fichier confié — chemin relatif, nom, type, taille, \
         empreinte — et jamais ses octets (S50). C'est de la connaissance : elle voyage. \
         Le fichier, lui, voyage par le dépôt git",
    ),
    c("canal", Nature::Durable, "la sortie déclarée (S32)"),
    c(
        "page_declaree",
        Nature::Durable,
        "les pages d'un module, socle et surcharges de projet (`intra-contexte-local`).          Déclaré, donc durable",
    ),
    c(
        "page_composant",
        Nature::Durable,
        "quels sujets figurent dans quelle page. C'est du placement décidé, pas un          calcul refaisable ailleurs",
    ),
    c(
        "contexte_global",
        Nature::Durable,
        "l'organisation d'un groupe : quels modules, dans quel ordre \
         (`intra-contexte-global`). Elle ne change que par décision humaine, donc elle \
         se transporte au lieu de se recalculer",
    ),
    c("checkin", Nature::Durable, "ce que quelqu'un a noté de son travail"),
    c("declencheur", Nature::Durable, "une condition déclarée (S29)"),
    c("dossier", Nature::Durable, "le rangement décidé par l'utilisateur"),
    c(
        "elagage",
        Nature::Durable,
        "une proposition et la décision qui l'a suivie (S53) : c'est un choix humain, \
         pas un calcul refaisable ailleurs",
    ),
    c(
        "element_connaissance",
        Nature::Durable,
        "**le cœur** : la connaissance ingérée, identifiée par un `uid` qui ne dépend \
         d'aucun magasin (S5)",
    ),
    c("element_relation", Nature::Durable, "les liens entre éléments (S10)"),
    c(
        "fichier",
        Nature::Durable,
        "un chemin **et pourquoi** il est suivi. Le chemin peut ne pas exister ailleurs ; \
         la raison, si",
    ),
    c("fournisseur", Nature::Durable, "la table de routage déclarée (S17)"),
    c(
        "invitation_regle",
        Nature::Durable,
        "quel sujet s'invite chez quel module et sous quelle condition — une déclaration, \
         elle voyage",
    ),
    c(
        "proposition_organisation",
        Nature::Durable,
        "une proposition et la décision qui l'a suivie — oui comme non \
         (`intra-decision-conservee`). Un choix humain, pas un calcul refaisable ailleurs, \
         comme `elagage` (S53)",
    ),
    c(
        "vue_membre",
        Nature::Durable,
        "les arêtes du graphe ET/OU (`intra-graphe-et-ou`) : de quoi une vue composée          a besoin. Déclaré, donc durable",
    ),
    c(
        "vue",
        Nature::Durable,
        "la table de routage des vues (`intra-vue-table`) : ce qui sait montrer quoi, et          à quel prix. Miroir de `fournisseur`, et durable pour la même raison — c'est          une déclaration, pas une mesure",
    ),
    c(
        "sujet_presentable",
        Nature::Durable,
        "le vocabulaire de « la chose à montrer » (`intra-sujet-vocabulaire`) : un genre          et un code, déclarés. C'est du nommage décidé, il voyage",
    ),
    c(
        "groupe_projet",
        Nature::Durable,
        "l'ensemble de projets qui partagent une organisation, **déclaré** et jamais \
         déduit (`intra-groupe-projet`). C'est une décision, pas un calcul : elle voyage",
    ),
    c(
        "groupe_projet_membre",
        Nature::Durable,
        "l'appartenance d'un projet à son groupe — décidée elle aussi, et sans elle le \
         groupe transporté n'aurait aucun membre à l'arrivée",
    ),
    c("lancement", Nature::Durable, "ce qu'on lance pour ce projet, décidé une fois"),
    c(
        "module_graphique",
        Nature::Durable,
        "le catalogue des modules et, pour chacun, **le problème qu'il règle mieux \
         qu'ailleurs** (`intra-module-admission`). Ce critère est une décision : il voyage",
    ),
    c(
        "memoire",
        Nature::Durable,
        "les valeurs acquises — réponses, produits de recettes. Les repayer serait \
         exactement ce que la couche décision évite (S16)",
    ),
    c("option_question", Nature::Durable, "le questionnaire déclaré"),
    c("projet", Nature::Durable, "le projet lui-même"),
    c("projet_app", Nature::Durable, "les outils d'un projet"),
    c("projet_dossier", Nature::Durable, "le rangement N-N"),
    c("projet_tag", Nature::Durable, "les étiquettes d'un projet"),
    c("proposition", Nature::Durable, "ce qui a été proposé à quelqu'un"),
    c("question", Nature::Durable, "le questionnaire déclaré"),
    c("recette", Nature::Durable, "la déclaration centrale de la couche décision (S16)"),
    c("recette_etape", Nature::Durable, "l'enchaînement déclaré (S18)"),
    c("recette_ingredient", Nature::Durable, "ce qu'une recette exige (S16)"),
    c(
        "registre_entree",
        Nature::Durable,
        "les vocabulaires ouverts (S8) : sans eux, ce qui arrive serait refusé à \
         l'entrée",
    ),
    c("reponse", Nature::Durable, "ce que quelqu'un a répondu"),
    c("session", Nature::Durable, "l'historique de travail"),
    c(
        "sollicitation",
        Nature::Durable,
        "une question posée survit à la fermeture de l'app (S20) — et donc au \
         changement d'appareil",
    ),
    c("tache", Nature::Durable, "ce qu'il reste à faire"),
    c("tache_dependance", Nature::Durable, "l'ordre entre les tâches"),
    c("tag", Nature::Durable, "le vocabulaire d'étiquettes"),
    c("type_connaissance", Nature::Durable, "le vocabulaire de types, enrichi à l'entrée"),
    c("validite", Nature::Durable, "la durée de fraîcheur déclarée (S30)"),
];

/// La nature d'une table, `None` si elle n'est pas classée — ce qui est un
/// défaut, pas un cas normal.
pub fn nature(table: &str) -> Option<Nature> {
    CLASSEMENT
        .iter()
        .find(|c| c.table == table.trim())
        .map(|c| c.nature)
}

/// Le classement complet d'une table, raison comprise.
pub fn classement(table: &str) -> Option<&'static Classement> {
    CLASSEMENT.iter().find(|c| c.table == table.trim())
}

/// **Le périmètre** : les tables qui voyagent, et elles seules.
///
/// Il n'existe aucune fonction pour en ajouter une : élargir le périmètre
/// demande de modifier [`CLASSEMENT`], donc du code relu.
pub fn perimetre() -> Vec<&'static str> {
    CLASSEMENT
        .iter()
        .filter(|c| c.nature.voyage())
        .map(|c| c.table)
        .collect()
}

/// **Le refus.** Une table inconnue du classement ne voyage pas : en cas de
/// doute, on ne transporte pas.
pub fn exiger(table: &str) -> AppResult<Nature> {
    nature(table).ok_or_else(|| {
        anyhow::anyhow!(
            "table « {table} » non classée : on ne transporte pas ce dont on ignore la \
             nature. Classe-la dans `extraction::CLASSEMENT` — durable, dérivé, \
             confidentiel ou binaire — en disant pourquoi.",
            table = table.trim()
        )
        .into()
    })
}

// ── Ce qui sort effectivement du magasin ────────────────────────────────────

/// Un élément qui n'a pas voyagé, et pourquoi.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Exclusion {
    pub uid: String,
    pub type_code: String,
    pub parce_que: String,
}

/// Ce qu'une extraction a retenu — et ce qu'elle a laissé.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Extraction {
    pub elements: Vec<ElementCanonique>,
    /// Dernier rang de journal couvert : c'est là qu'on reprendra.
    pub rang: Option<i64>,
    /// **Rendu, pas tu.** Une extraction silencieuse laisserait croire que tout
    /// est parti.
    pub exclus: Vec<Exclusion>,
}

/// **Extrait ce qui a changé depuis un rang**, en ne gardant que ce qui voyage.
///
/// Passe par le contrat de magasin (S36) et par lui seul : c'est ce qui rend
/// l'extraction identique quel que soit le moteur, y compris celui d'un
/// navigateur.
pub async fn extraire(
    db: &Db,
    magasin: &dyn Magasin,
    depuis: Option<i64>,
) -> AppResult<Extraction> {
    let transitions = magasin.journal(depuis).await?;
    let rang = transitions.iter().map(|t| t.rang).max();

    let confidentiels = crate::registre::codes(db, REGISTRE_TYPE_CONFIDENTIEL).await?;
    let concernes: std::collections::BTreeSet<String> =
        transitions.into_iter().map(|t| t.sujet).collect();

    let tous = magasin.retrouver(&FiltreElements::default()).await?;
    let mut elements = Vec::new();
    let mut exclus = Vec::new();

    for element in tous {
        if !concernes.contains(&element.uid) {
            continue;
        }
        if confidentiels.iter().any(|t| t == &element.type_code) {
            exclus.push(Exclusion {
                uid: element.uid.clone(),
                type_code: element.type_code.clone(),
                parce_que: format!(
                    "le type « {} » est déclaré confidentiel dans le registre \
                     « {REGISTRE_TYPE_CONFIDENTIEL} » : il ne sort pas de cette machine.",
                    element.type_code
                ),
            });
            continue;
        }
        elements.push(element);
    }

    Ok(Extraction {
        elements,
        rang,
        exclus,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seul_le_durable_voyage() {
        assert!(Nature::Durable.voyage());
        for immobile in [Nature::Derive, Nature::Confidentiel, Nature::Binaire] {
            assert!(!immobile.voyage(), "{immobile:?} ne doit pas voyager");
        }
    }

    #[test]
    fn le_classement_ne_dit_jamais_deux_fois_la_meme_table() {
        let mut vues = std::collections::BTreeSet::new();
        for c in CLASSEMENT {
            assert!(vues.insert(c.table), "« {} » classée deux fois", c.table);
            assert!(
                !c.parce_que.trim().is_empty(),
                "« {} » sans raison : c'est la raison qu'on relira",
                c.table
            );
        }
    }

    #[test]
    fn une_table_inconnue_ne_voyage_pas() {
        let erreur = exiger("table_inventee").unwrap_err().to_string();
        assert!(erreur.contains("non classée"), "{erreur}");
        assert!(erreur.contains("on ne transporte pas"), "{erreur}");
    }
}
