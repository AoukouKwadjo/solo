//! Le budget d'interruptions — tâche d'idéation `archi-budget-sollicitation`.
//!
//! « Borner le nombre d'interruptions par unité de temps. Au-delà du budget, les
//! sollicitations **ne disparaissent pas** : elles sont triées, les plus urgentes
//! passent, les autres attendent ou rejoignent un endroit consultable à la
//! demande. **Le budget prime sur l'urgence déclarée** d'un déclencheur, sans
//! quoi tout se déclarera urgent. Un compteur et un tri, donc entièrement
//! déterministe. »
//!
//! ## Le budget est global, pas par projet
//!
//! C'est la décision structurante de ce module, et elle découle de S17 :
//! l'attention est *« la seule ressource dont ce projet n'a qu'un exemplaire,
//! puisqu'il n'a qu'un développeur »*. Un budget par projet donnerait, sur
//! quarante projets, quarante fois le budget — c'est-à-dire aucun. La personne
//! interrompue est la même partout ; le compteur aussi.
//!
//! ## Poser n'est pas interrompre
//!
//! Une demande **naît** (`cree_le`) sans déranger personne ; elle devient une
//! interruption quand elle est **présentée** (`emise_le`, migration 0027).
//! Préparer une recette à qui il manque six ingrédients ne consomme donc pas six
//! interruptions d'avance : rien n'a encore été montré.
//!
//! ## Un groupe compte pour une
//!
//! S21 a établi que plusieurs manques d'une même recette ne font **qu'une**
//! demande. L'unité du budget est donc le **groupe**, pas la ligne — sinon le
//! regroupement construit en S21 serait annulé par le compteur de S40.
//!
//! ## Ce que « le budget prime sur l'urgence » veut dire exactement
//!
//! Le tri décide **qui passe en premier** ; il ne décide jamais **combien
//! passent**. Une demande non reportable est servie avant les autres, et si le
//! budget est épuisé elle attend comme les autres. Sans cette règle, il suffirait
//! de se déclarer urgent pour franchir la borne — et tout se déclarerait urgent,
//! ce qui reviendrait à n'avoir aucun budget tout en croyant en avoir un.

use serde::Serialize;

use crate::db::Db;
use crate::error::AppResult;
use crate::sollicitation::{Sollicitation, OUVERTE};

/// **Le budget.** Constante déclarée, jamais dérivée d'une mesure (S34) : un
/// budget calculé sur ce que l'outil interrompt déjà entérinerait le niveau
/// d'interruption actuel, quel qu'il soit.
///
/// Six par heure : une toutes les dix minutes en moyenne, assez pour que
/// l'outil serve, assez peu pour qu'on puisse travailler entre deux.
pub const PAR_HEURE: i64 = 6;

/// La fenêtre glissante sur laquelle le budget se compte.
pub const FENETRE_SECONDES: i64 = 3_600;

/// Où en est le budget. Publié tel quel : l'idéation note que « le journal
/// mesure déjà de quoi savoir si le réglage est bon » — encore faut-il que le
/// réglage et sa consommation soient lisibles.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Etat {
    /// Interruptions émises dans la fenêtre (en **groupes**, pas en lignes).
    pub emises: i64,
    pub budget: i64,
    pub reste: i64,
    pub fenetre_secondes: i64,
    /// Demandes ouvertes que personne n'a encore vues. Une valeur qui ne
    /// redescend jamais dit que le budget est trop serré — c'est le signal, et
    /// il n'a pas besoin d'être interprété par le moteur.
    pub en_attente: i64,
}

/// Une demande qui attend, et pourquoi.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Attente {
    pub sollicitation: Sollicitation,
    pub parce_que: String,
}

/// Ce qu'un passage a décidé. Rien n'est perdu : ce qui n'est pas dans
/// `passent` est dans `attendent`, et reste ouvert.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Repartition {
    pub passent: Vec<Sollicitation>,
    pub attendent: Vec<Attente>,
    pub etat: Etat,
}

/// Clé de l'unité d'interruption : le groupe, ou la demande seule.
fn unite(s: &Sollicitation) -> String {
    match s.groupe.as_deref().map(str::trim) {
        Some(g) if !g.is_empty() => format!("groupe:{g}"),
        _ => format!("seule:{}", s.id),
    }
}

/// **Le tri.** Entièrement déterministe : aucun hasard, aucune date de lecture,
/// aucun score flottant.
///
/// L'ordre, et rien d'autre :
/// 1. **non reportable d'abord** — « pas maintenant » n'est pas acceptable pour
///    celle-ci, c'est la seule urgence qui soit *déclarée* (S21) ;
/// 2. **la plus ancienne ensuite** — attendre longtemps finit par passer devant,
///    sinon une demande peu urgente n'est jamais servie ;
/// 3. **l'identifiant** — pour que deux exécutions donnent le même résultat.
fn rang(unite: &[&Sollicitation]) -> (i64, String, i64) {
    let reportable = unite.iter().map(|s| s.reportable).min().unwrap_or(1);
    let plus_ancienne = unite
        .iter()
        .map(|s| s.cree_le.clone())
        .min()
        .unwrap_or_default();
    let id = unite.iter().map(|s| s.id).min().unwrap_or(i64::MAX);
    (reportable, plus_ancienne, id)
}

/// **La décision, en fonction pure.** Ni base, ni horloge : les mêmes demandes
/// et le même compteur donnent toujours la même répartition — ce que l'idéation
/// exige (« un compteur et un tri, donc entièrement déterministe »).
pub fn repartir(ouvertes: &[Sollicitation], deja_emises: i64) -> (Vec<Sollicitation>, Vec<Attente>) {
    let mut unites: std::collections::BTreeMap<String, Vec<&Sollicitation>> = Default::default();
    for s in ouvertes {
        unites.entry(unite(s)).or_default().push(s);
    }

    let mut ordonnees: Vec<(String, Vec<&Sollicitation>)> = unites.into_iter().collect();
    ordonnees.sort_by(|(_, a), (_, b)| rang(a).cmp(&rang(b)));

    let reste = (PAR_HEURE - deja_emises).max(0);
    let mut passent = Vec::new();
    let mut attendent = Vec::new();

    for (position, (_, unite)) in ordonnees.into_iter().enumerate() {
        // Le tri a décidé l'ordre ; le budget décide le nombre. Une demande non
        // reportable est **servie en premier**, jamais **en plus**.
        if (position as i64) < reste {
            passent.extend(unite.into_iter().cloned());
            continue;
        }
        let parce_que = format!(
            "budget d'interruptions atteint : {deja_emises} sur {PAR_HEURE} par heure déjà \
             émises. Cette demande reste ouverte et consultable — elle n'est ni perdue, ni \
             refusée ; elle passera dès que la fenêtre se libère.",
        );
        attendent.extend(unite.into_iter().map(|s| Attente {
            sollicitation: s.clone(),
            parce_que: parce_que.clone(),
        }));
    }
    (passent, attendent)
}

/// Interruptions déjà émises dans la fenêtre, comptées **en groupes**.
///
/// La fenêtre est calculée par le magasin (`strftime`), pas par le cœur : lire
/// l'heure est situé (S37).
async fn emises_dans_la_fenetre(db: &Db) -> AppResult<i64> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT COALESCE(NULLIF(groupe, ''), 'seule-' || id)) \
         FROM sollicitation \
         WHERE emise_le IS NOT NULL \
           AND emise_le >= strftime('%Y-%m-%dT%H:%M:%fZ','now', ?)",
    )
    .bind(format!("-{FENETRE_SECONDES} seconds"))
    .fetch_one(db)
    .await?;
    Ok(n)
}

/// Demandes ouvertes que personne n'a encore vues.
async fn jamais_emises(db: &Db) -> AppResult<Vec<Sollicitation>> {
    let lignes = sqlx::query_as::<_, Sollicitation>(
        "SELECT id, uid, projet_id, concept, libelle, genre, proposee, statut, reponse, \
                recette, groupe, reportable, reversible, format, options, cree_le \
         FROM sollicitation WHERE statut = ? AND emise_le IS NULL \
         ORDER BY cree_le, id",
    )
    .bind(OUVERTE)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Où en est le budget, sans rien émettre.
pub async fn etat(db: &Db) -> AppResult<Etat> {
    let emises = emises_dans_la_fenetre(db).await?;
    let en_attente = jamais_emises(db).await?.len() as i64;
    Ok(Etat {
        emises,
        budget: PAR_HEURE,
        reste: (PAR_HEURE - emises).max(0),
        fenetre_secondes: FENETRE_SECONDES,
        en_attente,
    })
}

/// **Émet ce que le budget permet**, et dit ce qui attend.
///
/// Marque `emise_le` sur ce qui passe : c'est ce qui rend l'opération
/// idempotente au sens utile — rappeler la fonction ne représente pas deux fois
/// la même demande, et ne la fait pas payer deux fois.
pub async fn emettre(db: &Db) -> AppResult<Repartition> {
    let deja = emises_dans_la_fenetre(db).await?;
    let candidates = jamais_emises(db).await?;
    let (passent, attendent) = repartir(&candidates, deja);

    for s in &passent {
        sqlx::query(
            "UPDATE sollicitation SET emise_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
             WHERE id = ? AND emise_le IS NULL",
        )
        .bind(s.id)
        .execute(db)
        .await?;
    }

    let etat = etat(db).await?;
    Ok(Repartition {
        passent,
        attendent,
        etat,
    })
}

/// **L'endroit consultable à la demande.** Ce qui attend n'est pas caché : c'est
/// exactement le point de l'idéation — au-delà du budget, les sollicitations ne
/// disparaissent pas.
pub async fn en_attente(db: &Db, projet_id: Option<i64>) -> AppResult<Vec<Sollicitation>> {
    let toutes = jamais_emises(db).await?;
    Ok(match projet_id {
        Some(p) => toutes.into_iter().filter(|s| s.projet_id == p).collect(),
        None => toutes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demande(id: i64, reportable: i64, groupe: Option<&str>, cree_le: &str) -> Sollicitation {
        Sollicitation {
            id,
            uid: format!("u{id}"),
            projet_id: 1,
            concept: format!("c{id}"),
            libelle: String::new(),
            genre: "question".into(),
            proposee: None,
            statut: OUVERTE.into(),
            reponse: None,
            recette: None,
            groupe: groupe.map(str::to_string),
            reportable,
            reversible: 0,
            format: "texte".into(),
            options: String::new(),
            cree_le: cree_le.into(),
        }
    }

    #[test]
    fn le_budget_prime_sur_l_urgence_declaree() {
        // Dix demandes, toutes déclarées non reportables. Si l'urgence pouvait
        // franchir la borne, les dix passeraient — et tout se déclarerait urgent.
        let d: Vec<Sollicitation> = (1..=10)
            .map(|i| demande(i, 0, None, &format!("2026-09-08T10:0{i}")))
            .collect();
        let (passent, attendent) = repartir(&d, 0);
        assert_eq!(passent.len(), PAR_HEURE as usize);
        assert_eq!(attendent.len(), 10 - PAR_HEURE as usize);
    }

    #[test]
    fn le_non_reportable_passe_devant_sans_passer_en_plus() {
        let mut d: Vec<Sollicitation> = (1..=6)
            .map(|i| demande(i, 1, None, &format!("2026-09-08T09:0{i}")))
            .collect();
        // Arrivée en dernier, mais « pas maintenant » ne lui est pas permis.
        d.push(demande(99, 0, None, "2026-09-08T23:00"));

        let (passent, attendent) = repartir(&d, 0);
        assert_eq!(passent[0].id, 99, "la non reportable est servie en premier");
        assert_eq!(passent.len(), PAR_HEURE as usize, "et le budget n'a pas bougé");
        assert_eq!(attendent.len(), 1);
    }

    #[test]
    fn un_groupe_compte_pour_une_interruption() {
        // Douze demandes, mais six groupes : tout passe, parce que S21 dit
        // qu'un groupe est **une** demande.
        let mut d = Vec::new();
        for g in 1..=6 {
            for n in 0..2 {
                d.push(demande(g * 10 + n, 1, Some(&format!("g{g}")), "2026-09-08T10:00"));
            }
        }
        let (passent, attendent) = repartir(&d, 0);
        assert_eq!(passent.len(), 12, "douze lignes");
        assert!(attendent.is_empty(), "mais six interruptions seulement");
    }

    #[test]
    fn budget_epuise_rien_ne_passe_et_rien_ne_disparait() {
        let d: Vec<Sollicitation> = (1..=3)
            .map(|i| demande(i, 0, None, "2026-09-08T10:00"))
            .collect();
        let (passent, attendent) = repartir(&d, PAR_HEURE);
        assert!(passent.is_empty());
        assert_eq!(attendent.len(), 3, "elles attendent, elles ne sont pas refusées");
        assert!(attendent[0].parce_que.contains("ni perdue, ni refusée"));
    }

    #[test]
    fn la_plus_ancienne_finit_par_passer_devant() {
        let vieille = demande(50, 1, None, "2026-01-01T08:00");
        let recentes: Vec<Sollicitation> = (1..=10)
            .map(|i| demande(i, 1, None, "2026-09-08T10:00"))
            .collect();
        let mut d = recentes;
        d.push(vieille);
        let (passent, _) = repartir(&d, 0);
        assert_eq!(passent[0].id, 50, "sinon une demande peu urgente n'est jamais servie");
    }

    #[test]
    fn la_repartition_est_reproductible() {
        let d: Vec<Sollicitation> = (1..=9)
            .map(|i| demande(i, i % 2, None, "2026-09-08T10:00"))
            .collect();
        let a = repartir(&d, 1);
        let b = repartir(&d, 1);
        assert_eq!(a.0, b.0);
        assert_eq!(a.1, b.1);
    }
}
