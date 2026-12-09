-- Relations transverses entre éléments de connaissance (module Idéation).
--
-- L'arbre `element_connaissance.parent_id` porte l'imbrication naturelle
-- (problème → branche → cause ; principe → niveaux how-how). Mais certaines
-- relations sont TRANSVERSES et ne rentrent pas dans un arbre strict :
--   - un même principe TRIZ peut résoudre plusieurs causes différentes ;
--   - une action peut appartenir à plusieurs clusters ;
--   - une action peut dépendre d'une action issue d'une autre branche.
-- Ces cas exigent une arête nommée et typée entre deux éléments quelconques,
-- indépendante de la hiérarchie.
--
-- Claude Code écrit ces liens par `code` (cf. element_connaissance.cle) dans
-- `.solo/` ; Solo résout code → id à l'ingestion (`resoudre_relations`). Solo
-- ne déduit aucune relation : il transporte celles que Claude a décidées.
CREATE TABLE element_relation (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id BIGINT NOT NULL REFERENCES element_connaissance(id) ON DELETE CASCADE,
    cible_id  BIGINT NOT NULL REFERENCES element_connaissance(id) ON DELETE CASCADE,
    type      VARCHAR(16) NOT NULL CHECK (type IN ('resout','regroupe','depend_de')),
    cree_le   VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    UNIQUE(source_id, cible_id, type)
);

CREATE INDEX idx_relation_source ON element_relation(source_id);
CREATE INDEX idx_relation_cible  ON element_relation(cible_id);
