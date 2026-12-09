-- Extraction de la partie utile — tâche d'idéation `archi-extraction-utile`.
--
-- « Proposer, après analyse, de ne garder d'un lot que ce qui sert. Le contexte
-- ne transportant pas de binaire, l'analyse passe par une **instruction
-- fabriquée que la personne porte elle-même**. **L'action est proposée**, et
-- **l'original est conservé jusqu'à validation** : sous un modèle sans
-- historique d'asset, remplacer sans garde-fou transformerait un gain de place
-- en perte définitive. »
--
-- ## Pourquoi une table, alors qu'il suffirait d'un bouton
--
-- Parce que la proposition doit **survivre** au moment où elle est faite. Entre
-- l'instruction fabriquée, le passage par un outil qui sait lire les images, et
-- la validation de la personne, il y a un aller-retour hors de Solo — et
-- peut-être une nuit. Une proposition en mémoire vive obligerait à tout refaire.
--
-- ## Le garde-fou, écrit dans le schéma
--
-- `statut` commence à `proposee`, et **rien n'est retiré tant qu'il n'est pas
-- `validee`**. C'est la conséquence directe de `archi-fichier-depot` (S50) : un
-- asset n'a qu'un seul état, il n'y a pas d'historique, donc rien ne rattrape un
-- retrait fait trop tôt.

CREATE TABLE elagage (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    uid         VARCHAR(32) NOT NULL,
    projet_id   BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    -- L'instruction fabriquée, telle que la personne l'a portée.
    instruction TEXT NOT NULL DEFAULT '',
    -- Les emplacements à garder, séparés par des `|`.
    retenus     TEXT NOT NULL DEFAULT '',
    -- Ceux qu'on propose d'écarter. **Encore là** tant que rien n'est validé.
    ecartes     TEXT NOT NULL DEFAULT '',
    statut      VARCHAR(16) NOT NULL DEFAULT 'proposee'
                CHECK (statut IN ('proposee', 'validee', 'refusee')),
    -- Ce que la validation a réellement retiré, une fois faite.
    retires     TEXT NOT NULL DEFAULT '',
    cree_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE UNIQUE INDEX idx_elagage_uid ON elagage(uid);
CREATE INDEX idx_elagage_projet     ON elagage(projet_id, statut, id);
