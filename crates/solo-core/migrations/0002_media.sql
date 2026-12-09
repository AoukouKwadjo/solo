-- Modèle `media` : fichiers gérés/possédés par Solo (uploadés), avec contenu.
-- Distinct de `fichier` (sources suivies PAR RÉFÉRENCE, sans contenu) : `media`
-- stocke le contenu en data URL base64 (MEDIUMTEXT — une icône dépasse TEXT).
-- `collection` regroupe par usage (icone, piece-jointe…). `projet_id` NULL =
-- média global (non rattaché à un projet).
CREATE TABLE media (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    projet_id  BIGINT REFERENCES projet(id) ON DELETE CASCADE,
    collection VARCHAR(64) NOT NULL DEFAULT 'fichier',
    nom        TEXT NOT NULL,
    mime       TEXT NOT NULL,
    taille     BIGINT NOT NULL DEFAULT 0,
    contenu    MEDIUMTEXT NOT NULL,
    cree_le    VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE INDEX idx_media_projet ON media(projet_id, collection);
