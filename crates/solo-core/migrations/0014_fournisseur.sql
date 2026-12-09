-- Table de routage des fournisseurs — tâche d'idéation `archi-arbitrage-table`.
--
-- « Déclarer pour chaque ingrédient qui sait le livrer et à quel coût — le
-- magasin, un adaptateur, une question posée, ou la puissance de calcul.
-- Solliciter selon le coût — qui se compte en **deux dimensions distinctes,
-- machine et attention, jamais additionnées** — et écrire le résultat pour ne
-- jamais repayer deux fois. »
--
-- Les deux colonnes de coût sont séparées **dès l'origine**. L'idéation prévoyait
-- une tâche de correction (`archi-cout-attention`) parce que sa première version
-- rangeait l'utilisateur juste avant le calcul, donc le traitait comme presque
-- gratuit. Écrire l'erreur pour la corriger ensuite n'aurait rien appris : ce
-- qui reste à faire dans cette tâche-là, c'est l'**inversion selon le moment**,
-- qui suppose une notion de « pendant une exécution » qui n'existe pas encore.

CREATE TABLE fournisseur (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    uid     VARCHAR(32) NOT NULL,
    -- L'ingrédient livré, en vocabulaire contrôlé (`archi-concept-vocabulaire`).
    concept VARCHAR(64) NOT NULL,
    -- Qui livre : `magasin`, `adaptateur`, `question`, `calcul`, `recette`.
    -- Le vocabulaire vit dans le registre (`genre-fournisseur`) : en ajouter un
    -- ne demande pas de migration.
    genre   VARCHAR(32) NOT NULL,
    -- Ce que le genre désigne : un code de recette, un nom d'adaptateur, le
    -- libellé d'une question. Opaque au cœur, comme un repère de provenance.
    cible   VARCHAR(190),
    -- Deux grandeurs, sur la même échelle 0..3, JAMAIS additionnées :
    --   0 = gratuit · 1 = négligeable · 2 = sensible · 3 = cher
    -- « machine » se paie en temps et en ressources, « attention » se paie en
    -- interruptions. Les additionner reviendrait à dire qu'une seconde de calcul
    -- vaut une question posée à quelqu'un, ce qui est faux dans les deux sens.
    cout_machine   INTEGER NOT NULL,
    cout_attention INTEGER NOT NULL,
    actif   INTEGER NOT NULL DEFAULT 1,
    cree_le VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le  VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (cout_machine   BETWEEN 0 AND 3),
    CHECK (cout_attention BETWEEN 0 AND 3)
);

-- Un même (concept, genre, cible) ne se déclare qu'une fois : deux lignes
-- identiques aux coûts différents seraient deux avis sans arbitre.
CREATE UNIQUE INDEX idx_fournisseur_unique ON fournisseur(concept, genre, cible);
CREATE UNIQUE INDEX idx_fournisseur_uid    ON fournisseur(uid);
CREATE INDEX idx_fournisseur_concept       ON fournisseur(concept, actif);

-- ── Registre `genre-fournisseur` ────────────────────────────────────────────
-- Les quatre voies nommées par l'idéation, plus la recette, qui devient un
-- fournisseur comme un autre (`archi-recette-fournisseur`) — « toute la
-- composition en découle, sans machinerie supplémentaire ».
INSERT INTO registre_entree (uid, registre, code, libelle, description, ordre) VALUES
  (lower(hex(randomblob(16))), 'genre-fournisseur', 'magasin',    'Magasin',
   'La valeur est déjà connue : on la lit.',                                        10),
  (lower(hex(randomblob(16))), 'genre-fournisseur', 'adaptateur', 'Adaptateur',
   'Une source sait la produire sans rien demander à personne.',                    20),
  (lower(hex(randomblob(16))), 'genre-fournisseur', 'recette',    'Recette',
   'Une autre recette produit ce concept ; le demandeur n''a pas à le savoir.',     30),
  (lower(hex(randomblob(16))), 'genre-fournisseur', 'calcul',     'Calcul',
   'De la puissance de machine, sans interruption pour personne.',                  40),
  (lower(hex(randomblob(16))), 'genre-fournisseur', 'question',   'Question',
   'On demande à quelqu''un. Seule voie qui coûte de l''attention.',                50);
