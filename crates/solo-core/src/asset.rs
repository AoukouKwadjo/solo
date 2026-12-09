//! Les fichiers confiés — tâche d'idéation `archi-fichier-depot`.
//!
//! « Faire atterrir tout fichier confié dans les **ressources du projet** — un
//! emplacement déjà prévu par le contrat — et le pousser vers son **dépôt**, qui
//! devient sa référence en ligne. Le projet en devient propriétaire, donc la
//! règle « **par référence, jamais par copie** » s'applique de nouveau sans
//! exception. Le modèle ne connaît qu'**un seul état** d'un asset. Un envoi
//! depuis un appareil sans dépôt passe par l'agent qui possède le projet ; un
//! projet sans dépôt se replie sur un magasin local. »
//!
//! ## Par référence, jamais par copie
//!
//! C'est la décision n° 7 du projet, écrite le premier jour et contournée une
//! fois : `media` (migration 0002) stocke du base64. Elle reste pour les icônes
//! — classée **binaire** au sens de S41 — et n'est plus la voie des fichiers
//! confiés.
//!
//! Ici, **aucun octet**. Un chemin relatif, un nom, un type, une taille, une
//! empreinte : de quoi décrire, retrouver et constater un changement. Un test
//! structurel vérifie qu'aucune colonne ne porte de contenu.
//!
//! ## L'emplacement est dans le contrat, pas dans le code d'un client
//!
//! [`emplacement`] est une fonction **pure** : tous les clients rangent au même
//! endroit parce qu'ils posent la même question, pas parce qu'ils ont tous
//! recopié la même chaîne. Le chemin est **relatif au projet** — un chemin
//! absolu ne veut rien dire sur une autre machine, et l'asset voyage avec le
//! projet (S41).
//!
//! ## Un seul état
//!
//! Un chemin, une ligne. Pas d'historique d'asset, délibérément — et c'est
//! précisément ce qui rendra `archi-extraction-utile` dangereux sans garde-fou :
//! remplacer sans validation transformerait un gain de place en perte
//! définitive.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Le dossier de rangement, prévu par le contrat `.solo/`.
pub const DOSSIER: &str = ".solo/assets";

pub const LOCAL: &str = "local";
pub const AU_DEPOT: &str = "au-depot";

/// Un fichier confié, **décrit** — jamais contenu.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct Asset {
    pub id: i64,
    pub uid: String,
    pub projet_id: i64,
    pub nom: String,
    /// Relatif au projet, toujours.
    pub chemin: String,
    pub type_mime: String,
    pub taille: i64,
    pub empreinte: String,
    pub source: String,
    pub etat: String,
    pub parce_que: String,
    pub cree_le: String,
}

/// Ce qu'il faut pour confier un fichier. **Pas de champ « contenu »**, et ce
/// n'est pas un oubli : c'est la règle.
#[derive(Debug, Clone, Deserialize)]
pub struct NouvelAsset {
    pub nom: String,
    #[serde(default)]
    pub type_mime: String,
    #[serde(default)]
    pub taille: i64,
    #[serde(default)]
    pub empreinte: String,
    #[serde(default = "depot")]
    pub source: String,
    /// Le lot où le ranger, sous `.solo/assets/`. Absent = à la racine.
    /// Ranger un lot le fait compter pour **une** entrée (S54).
    #[serde(default)]
    pub dossier: Option<String>,
}

fn depot() -> String {
    "depot".to_string()
}

/// L'emplacement d'un fichier **rangé dans un lot**, sous `.solo/assets/`.
///
/// Un seul niveau, et les deux segments assainis séparément : un lot ne peut
/// donc pas plus sortir du dossier qu'un fichier seul. C'est ce qui rend le
/// quota de rangement (S54) capable de compter **en entrées** — quarante
/// maquettes dans un lot font une entrée là où on les range.
pub fn emplacement_dans(dossier: Option<&str>, nom: &str) -> String {
    match dossier.map(nom_sain).filter(|d| d != "sans-nom") {
        Some(d) => format!("{DOSSIER}/{d}/{}", nom_sain(nom)),
        None => emplacement(nom),
    }
}

/// **L'emplacement contractuel** d'un fichier confié, relatif au projet.
///
/// Le nom est assaini : un fichier confié ne doit pas pouvoir désigner un
/// emplacement en dehors des ressources du projet. Ce n'est pas de la
/// méfiance envers l'utilisateur — c'est que le nom vient parfois d'une source
/// automatique, et qu'un `..` s'y glisse sans intention.
pub fn emplacement(nom: &str) -> String {
    format!("{DOSSIER}/{}", nom_sain(nom))
}

/// Réduit un nom à quelque chose qui ne sort pas du dossier.
pub fn nom_sain(nom: &str) -> String {
    let sans_chemin = nom
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(nom)
        .trim()
        .trim_matches('.');
    let assaini: String = sans_chemin
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let assaini = assaini.trim().to_string();
    if assaini.is_empty() {
        "sans-nom".to_string()
    } else {
        assaini
    }
}

/// **Confie un fichier au projet** : enregistre sa référence.
///
/// Idempotent par emplacement — c'est le « un seul état ». Reconfier le même nom
/// met à jour la description (taille, empreinte) sans créer de seconde ligne ni
/// perdre l'identité de la première.
pub async fn confier(db: &Db, projet_id: i64, nouveau: &NouvelAsset) -> AppResult<Asset> {
    let nom = nom_sain(&nouveau.nom);
    if nouveau.taille < 0 {
        return Err(anyhow::anyhow!("taille négative : ce n'est pas un fichier").into());
    }
    let chemin = emplacement_dans(nouveau.dossier.as_deref(), &nom);

    // **Le contrôle à l'écriture** (`archi-quota-assets`, S54) : au-delà du
    // second seuil, le fichier n'entre pas — et on le dit maintenant, pendant
    // qu'il est encore temps de s'organiser. Même discipline que le concept
    // inconnu (S15) et le cycle de composition (S25).
    crate::quota::exiger(db, projet_id, &chemin, nouveau.taille).await?;

    sqlx::query(
        "INSERT INTO asset (uid, projet_id, nom, chemin, type_mime, taille, empreinte, source) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(projet_id, chemin) DO UPDATE SET \
           nom = excluded.nom, type_mime = excluded.type_mime, taille = excluded.taille, \
           empreinte = excluded.empreinte, source = excluded.source, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(projet_id)
    .bind(&nom)
    .bind(&chemin)
    .bind(&nouveau.type_mime)
    .bind(nouveau.taille)
    .bind(&nouveau.empreinte)
    .bind(&nouveau.source)
    .execute(db)
    .await?;

    obtenir(db, projet_id, &chemin)
        .await?
        .ok_or_else(|| anyhow::anyhow!("asset introuvable après enregistrement").into())
}

/// Un asset par son emplacement.
pub async fn obtenir(db: &Db, projet_id: i64, chemin: &str) -> AppResult<Option<Asset>> {
    let a = sqlx::query_as::<_, Asset>(
        "SELECT id, uid, projet_id, nom, chemin, type_mime, taille, empreinte, source, etat, \
                parce_que, cree_le FROM asset WHERE projet_id = ? AND chemin = ?",
    )
    .bind(projet_id)
    .bind(chemin.trim())
    .fetch_optional(db)
    .await?;
    Ok(a)
}

/// Les fichiers confiés d'un projet.
pub async fn lister(db: &Db, projet_id: i64) -> AppResult<Vec<Asset>> {
    let lignes = sqlx::query_as::<_, Asset>(
        "SELECT id, uid, projet_id, nom, chemin, type_mime, taille, empreinte, source, etat, \
                parce_que, cree_le FROM asset WHERE projet_id = ? ORDER BY nom",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// **Note l'état vis-à-vis du dépôt**, et pourquoi.
///
/// « Un projet sans dépôt se replie sur un magasin local » — le repli est
/// légitime, à condition d'être **dit**. Un asset qu'on croit poussé et qui ne
/// l'est pas est un fichier qu'on croit sauvegardé.
pub async fn noter_etat(db: &Db, id: i64, etat: &str, parce_que: &str) -> AppResult<Asset> {
    let etat = etat.trim();
    if etat != LOCAL && etat != AU_DEPOT {
        return Err(anyhow::anyhow!(
            "état d'asset inconnu : « {etat} ». Un fichier confié est « {LOCAL} » ou \
             « {AU_DEPOT} » — il n'y a pas de troisième endroit où il pourrait être."
        )
        .into());
    }
    sqlx::query(
        "UPDATE asset SET etat = ?, parce_que = ?, \
         maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?",
    )
    .bind(etat)
    .bind(parce_que)
    .bind(id)
    .execute(db)
    .await?;
    let a = sqlx::query_as::<_, Asset>(
        "SELECT id, uid, projet_id, nom, chemin, type_mime, taille, empreinte, source, etat, \
                parce_que, cree_le FROM asset WHERE id = ?",
    )
    .bind(id)
    .fetch_one(db)
    .await?;
    Ok(a)
}

/// Ce qui n'est pas (encore) au dépôt. La liste qu'on veut voir avant de changer
/// de machine.
pub async fn seulement_locaux(db: &Db, projet_id: Option<i64>) -> AppResult<Vec<Asset>> {
    let lignes = sqlx::query_as::<_, Asset>(
        "SELECT id, uid, projet_id, nom, chemin, type_mime, taille, empreinte, source, etat, \
                parce_que, cree_le FROM asset \
         WHERE etat = ? AND (? IS NULL OR projet_id = ?) ORDER BY projet_id, nom",
    )
    .bind(LOCAL)
    .bind(projet_id)
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

// ── Un fichier utile ici, absent mais résolvable (`archi-fichier-demande`) ──
//
// « Traiter un fichier utile ici comme un **ingrédient absent mais résolvable** :
// l'arbitrage le récupère depuis le dépôt ou depuis un agent qui l'a, et le
// garde. S'il reste introuvable, il demeure **descriptible** — nom, type,
// taille, provenance — parce que la connaissance n'a jamais contenu le binaire
// lui-même. Les solutions proposées sont **les fournisseurs déjà déclarés** :
// ré-envoyer, chercher ailleurs, ou renoncer. »
//
// La phrase qui compte est la deuxième. Ailleurs, un fichier manquant est un
// trou : plus de miniature, plus de nom, plus rien. Ici, la connaissance n'a
// jamais contenu le binaire — donc son absence n'enlève **rien** à ce qu'on en
// sait. C'est un bénéfice inattendu de la règle « par référence » (S50).

/// L'état d'un fichier confié, dans le vocabulaire de S31.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EtatAsset {
    /// Les octets sont là.
    Present,
    /// Absent d'ici, mais une voie déclarée sait le rendre.
    AbsentResolvable,
    /// Absent, et aucune voie ne sait le rendre — il reste **descriptible**.
    AbsentNonResolvable,
}

/// Une façon de retrouver un fichier absent.
///
/// Le `genre` vient du **vocabulaire déjà déclaré** (`genre-fournisseur`, S17) :
/// on ne réinvente pas un routage pour les fichiers. Les deux coûts suivent la
/// même règle qu'ailleurs, et **ne s'additionnent jamais** (S17/S19).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Solution {
    pub genre: String,
    /// Ce que le genre désigne : `depot`, l'uid d'un agent, …
    pub cible: Option<String>,
    pub cout_machine: i64,
    pub cout_attention: i64,
    pub parce_que: String,
}

/// **Les solutions déclarées** pour retrouver un fichier absent, dans l'ordre du
/// moment.
///
/// « Renoncer » n'est pas dans la liste, et ce n'est pas un oubli : renoncer,
/// c'est l'absence de solution retenue. Le refus se dit sur la demande (S21),
/// pas sur la voie.
pub async fn solutions(
    db: &Db,
    asset: &Asset,
    moment: crate::fournisseur::Moment,
) -> AppResult<Vec<Solution>> {
    let mut solutions = Vec::new();

    if asset.etat == AU_DEPOT {
        // Le dépôt en est la référence en ligne (S50) : c'est la voie la moins
        // chère, et elle ne dérange personne.
        solutions.push(Solution {
            genre: "magasin".into(),
            cible: Some("depot".into()),
            cout_machine: 1,
            cout_attention: 0,
            parce_que: format!(
                "« {} » a été poussé : le dépôt en est la référence en ligne, il suffit de \
                 le reprendre.",
                asset.nom
            ),
        });
    }

    // Un agent capable du disque **pourrait** l'avoir. « Pourrait » : rien ici
    // ne sait ce qu'il a — le savoir demanderait de lui parler, et le canal
    // n'existe pas encore. La voie est donc proposée, pas promise.
    for agent in crate::deport::agents(db).await? {
        if agent.sait(crate::verbe::DISQUE) {
            solutions.push(Solution {
                genre: "magasin".into(),
                cible: Some(agent.uid.clone()),
                cout_machine: 2,
                cout_attention: 0,
                parce_que: format!(
                    "« {} » a un disque : le fichier peut s'y trouver. La demande part en \
                     file, et rien n'est promis avant sa réponse.",
                    agent.nom
                ),
            });
        }
    }

    // Ré-envoyer : la voie de secours universelle, et la seule qui coûte de
    // l'attention (S17).
    solutions.push(Solution {
        genre: "question".into(),
        cible: None,
        cout_machine: 0,
        cout_attention: 2,
        parce_que: format!(
            "personne ne peut le retrouver tout seul : « {} » se redemande. C'est la voie \
             qui marche partout, et la seule qui dérange quelqu'un.",
            asset.nom
        ),
    });

    solutions.sort_by(|a, b| {
        crate::fournisseur::ordre_couts(
            moment,
            (a.cout_machine, a.cout_attention),
            (b.cout_machine, b.cout_attention),
        )
        .then_with(|| a.genre.cmp(&b.genre))
        .then_with(|| a.cible.cmp(&b.cible))
    });
    Ok(solutions)
}

/// L'état d'un fichier, sachant s'il est **physiquement là** — ce que seul un
/// agent peut dire (S37).
///
/// Une seule voie qui coûte de l'attention ne suffit pas à dire « résolvable » :
/// redemander à quelqu'un n'est pas une résolution, c'est un aveu. La nuance
/// vient de S31, où `absent-resolvable` veut dire *que la machine sait faire*.
pub fn etat(present_ici: bool, solutions: &[Solution]) -> EtatAsset {
    if present_ici {
        return EtatAsset::Present;
    }
    if solutions.iter().any(|s| s.genre != "question") {
        EtatAsset::AbsentResolvable
    } else {
        EtatAsset::AbsentNonResolvable
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_emplacement_est_celui_du_contrat() {
        assert_eq!(emplacement("maquette.png"), ".solo/assets/maquette.png");
    }

    #[test]
    fn un_nom_ne_peut_pas_sortir_du_dossier() {
        for tentative in [
            "../../etc/passwd",
            "..\\..\\windows\\system32\\a.dll",
            "/absolu/ailleurs.png",
        ] {
            let chemin = emplacement(tentative);
            assert!(
                chemin.starts_with(DOSSIER) && !chemin.contains(".."),
                "« {tentative} » sort du dossier : {chemin}"
            );
        }
    }

    #[test]
    fn un_nom_vide_reste_nommable() {
        assert_eq!(nom_sain("   "), "sans-nom");
        assert_eq!(nom_sain("..."), "sans-nom");
    }

    #[test]
    fn les_noms_ordinaires_ne_sont_pas_abimes() {
        assert_eq!(nom_sain("Maquette v2.png"), "Maquette v2.png");
        assert_eq!(nom_sain("schema_bd-final.pdf"), "schema_bd-final.pdf");
    }
}
