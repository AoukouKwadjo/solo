-- Observations d'auto-audit — tâche d'idéation `archi-signature-recette`.
--
-- « Calculer la signature d'une recette — ingrédients, produit, verbes — et
-- signaler deux signatures identiques comme quasi-doublon. Produire les
-- observations calculables : recette jamais déclenchée, déclencheur qui
-- n'aboutit jamais, ingrédient systématiquement manquant réclamant un
-- fournisseur. »
--
-- Pourquoi une table distincte de `anomalie` : une anomalie porte sur les
-- **données d'un projet** (un code orphelin dans ses fichiers, une colonne non
-- réclamée dans son import) et a donc un `projet_id`. Une observation porte sur
-- les **déclarations**, qui sont globales — deux recettes en double le sont pour
-- tout le monde. Les mélanger aurait obligé à inventer un projet fictif pour
-- ranger ce qui n'appartient à aucun.

CREATE TABLE observation (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    uid     VARCHAR(32) NOT NULL,
    -- `quasi-doublon`, `ingredient-sans-fournisseur`, …
    genre   VARCHAR(32) NOT NULL,
    -- Ce sur quoi porte l'observation (code de recette, de concept…).
    sujet   VARCHAR(190) NOT NULL,
    -- Ce qu'il faudrait faire. Comme pour `anomalie` : détecter ne fait pas
    -- gagner de temps, c'est la phrase qui dit quoi faire qui en fait gagner.
    detail  TEXT NOT NULL,
    cree_le VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le  VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- La constater dix fois n'en fait pas dix.
CREATE UNIQUE INDEX idx_observation_unique ON observation(genre, sujet);
CREATE UNIQUE INDEX idx_observation_uid    ON observation(uid);
