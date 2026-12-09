-- Table de déclencheurs déclarés — tâche d'idéation `archi-declencheur`.
--
-- « Déclarer **en donnée** une condition et la recette qu'elle lance. Ajouter
-- « le marketing recadre quand la cible bouge » devient **une ligne**, sans
-- qu'aucun domaine n'ait besoin de code ni ne surveille quoi que ce soit. »
--
-- C'est la consolidation : au lieu que chaque domaine surveille ce qui
-- l'intéresse — et duplique la surveillance —, il **déclare** ce qui doit le
-- réveiller. Un seul mécanisme observe, pour tout le monde.

CREATE TABLE declencheur (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    uid     VARCHAR(32) NOT NULL,
    code    VARCHAR(64) NOT NULL,
    libelle VARCHAR(190),
    -- Ce qu'on observe. Vocabulaire **fermé**, fixé dans le binaire
    -- (`crate::declencheur::CONDITIONS`) : une condition qu'aucun code ne sait
    -- évaluer serait une déclaration acceptée qui ne se déclencherait jamais —
    -- le pire des silences. Même raisonnement que pour les verbes (S18), pour
    -- une raison différente : là c'était la sécurité, ici c'est le silence.
    condition VARCHAR(32) NOT NULL,
    -- Sur quoi porte la condition : un code de recette, un concept, un genre
    -- d'anomalie… Son sens dépend de la condition.
    sujet   VARCHAR(190) NOT NULL,
    -- La recette à lancer. Vérifiée à l'écriture : un déclencheur qui vise une
    -- recette inexistante ne se remarquerait qu'au moment où il se déclenche.
    recette VARCHAR(64) NOT NULL,
    actif   INTEGER NOT NULL DEFAULT 1,
    cree_le VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le  VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE UNIQUE INDEX idx_declencheur_code ON declencheur(code);
CREATE UNIQUE INDEX idx_declencheur_uid  ON declencheur(uid);
CREATE INDEX idx_declencheur_actif       ON declencheur(actif, condition);
