-- Dossiers d'organisation du bureau : une hiérarchie (parent_id) pour ranger les
-- projets, comme des dossiers de bureau. C'est un pur regroupement d'affichage
-- propre à Solo — distinct des `tag` (catégories transverses, un projet peut en
-- avoir plusieurs) et des dossiers du système de fichiers (`projet.chemin`).
CREATE TABLE dossier (
  id        INTEGER      PRIMARY KEY AUTOINCREMENT,
  nom       VARCHAR(190) NOT NULL,
  parent_id INTEGER      REFERENCES dossier(id) ON DELETE CASCADE, -- NULL = racine
  ordre     INTEGER,
  cree_le   VARCHAR(32)  NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE INDEX idx_dossier_parent ON dossier(parent_id);

-- Un projet appartient à au plus un dossier (NULL = posé à la racine du bureau).
-- ON DELETE SET NULL : supprimer un dossier remet ses projets à la racine.
ALTER TABLE projet ADD COLUMN dossier_id INTEGER REFERENCES dossier(id) ON DELETE SET NULL;
