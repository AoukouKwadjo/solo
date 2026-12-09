-- Canaux de sortie déclarés — tâche d'idéation `archi-canal-sortie`.
--
-- « Déclarer les canaux de sortie — écran, document produit, envoi vers un
-- service tiers — **comme les fournisseurs sont déclarés en entrée**. La
-- symétrie est exacte : un service externe est une **entrée** quand on
-- l'interroge et un **canal** quand on lui parle. Ajouter un canal ne doit
-- toucher qu'une table de correspondance ; s'il faut modifier les états, la
-- frontière est mal posée. »
--
-- La table est donc le miroir de `fournisseur` : même clé (concept, genre,
-- cible), même portée (socle ou projet), mêmes deux coûts jamais additionnés.
-- Ce qui change est le sens de la flèche.

CREATE TABLE canal (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    uid     VARCHAR(32) NOT NULL,
    -- Ce qu'on publie, en vocabulaire contrôlé.
    concept VARCHAR(64) NOT NULL,
    -- Par où : `ecran`, `document`, `service`. Vocabulaire dans le registre
    -- (`genre-canal`), donc extensible sans recompiler — comme les genres de
    -- fournisseurs.
    genre   VARCHAR(32) NOT NULL,
    -- Ce que le genre désigne : un gabarit, une URL, un nom d'écran. Opaque au
    -- cœur, comme la cible d'un fournisseur.
    cible   VARCHAR(190),
    cout_machine   INTEGER NOT NULL,
    cout_attention INTEGER NOT NULL,
    -- Portée, comme pour les voies : NULL = le socle, sinon ce projet seul.
    projet_id BIGINT REFERENCES projet(id) ON DELETE CASCADE,
    actif   INTEGER NOT NULL DEFAULT 1,
    cree_le VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le  VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (cout_machine   BETWEEN 0 AND 3),
    CHECK (cout_attention BETWEEN 0 AND 3)
);

-- Même normalisation des absences que pour `fournisseur` : deux NULL ne sont pas
-- égaux en SQLite, et l'index ne mordrait pas.
CREATE UNIQUE INDEX idx_canal_unique
    ON canal(concept, genre, COALESCE(cible, ''), COALESCE(projet_id, 0));
CREATE UNIQUE INDEX idx_canal_uid ON canal(uid);
CREATE INDEX idx_canal_concept    ON canal(concept, actif);

-- ── Registre `genre-canal` ──────────────────────────────────────────────────
INSERT INTO registre_entree (uid, registre, code, libelle, description, ordre) VALUES
  (lower(hex(randomblob(16))), 'genre-canal', 'ecran',    'Écran',
   'Montré dans l''interface. Ne coûte rien à la machine.',                      10),
  (lower(hex(randomblob(16))), 'genre-canal', 'document', 'Document',
   'Écrit dans un fichier produit — la cible dit lequel.',                       20),
  (lower(hex(randomblob(16))), 'genre-canal', 'service',  'Service tiers',
   'Envoyé à un service externe. Le même service peut être un fournisseur.',     30);
