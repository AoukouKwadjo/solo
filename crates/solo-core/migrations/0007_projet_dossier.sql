-- Un projet peut désormais appartenir à PLUSIEURS dossiers de bureau (comme un
-- raccourci rangé dans plusieurs dossiers). On remplace la relation 1-N portée
-- par `projet.dossier_id` par une table de liaison N-N `projet_dossier`, sur le
-- même modèle que `projet_tag`.
CREATE TABLE projet_dossier (
  projet_id  INTEGER NOT NULL REFERENCES projet(id)  ON DELETE CASCADE,
  dossier_id INTEGER NOT NULL REFERENCES dossier(id) ON DELETE CASCADE,
  PRIMARY KEY (projet_id, dossier_id)
);

CREATE INDEX idx_projet_dossier_dossier ON projet_dossier(dossier_id);

-- Reprise des rangements existants (`projet.dossier_id`) dans la table de liaison.
INSERT OR IGNORE INTO projet_dossier (projet_id, dossier_id)
SELECT id, dossier_id FROM projet WHERE dossier_id IS NOT NULL;

-- `projet.dossier_id` devient obsolète. SQLite ne sait pas DROP COLUMN de façon
-- portable ici (versions anciennes) ; on le laisse en place, ignoré par le code.
-- La source de vérité du rangement est désormais `projet_dossier`.
