-- Journal des anomalies d'entrée — tâche d'idéation `archi-id-validation`.
--
-- « Arrêter l'entrée et le signaler lorsqu'un code est ambigu, dupliqué ou
-- orphelin, au lieu de le laisser disparaître sans trace. Effort minime, et
-- cela supprime d'un coup la classe de bugs la plus coûteuse à diagnostiquer. »
--
-- Ce que faisait le code jusqu'ici, en trois endroits :
--   `continue; // cle non résolue → lien ignoré`
--   `continue; // type inconnu → ignoré`
--   un `ON CONFLICT DO UPDATE` qui repointait une désignation sans rien dire.
-- Dans les trois cas, l'information écrite à la main disparaissait entre
-- l'auteur du fichier et la base, sans que personne ne puisse le constater.
--
-- Une anomalie n'est pas une erreur fatale : l'ingestion continue. Ce qui
-- change, c'est qu'elle **laisse une trace consultable** au lieu du silence.

CREATE TABLE anomalie (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    uid       VARCHAR(32) NOT NULL,
    projet_id BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    -- `code-duplique`, `code-orphelin`, `type-relation-inconnu`, … Pas de CHECK :
    -- une nouvelle famille d'anomalie ne doit pas demander de migration
    -- (la leçon de `ingestion.source`, migration 0009).
    genre     VARCHAR(32) NOT NULL,
    -- La désignation en cause, telle qu'elle est écrite dans le fichier.
    code      VARCHAR(190) NOT NULL,
    -- Une phrase lisible par un humain : c'est elle qui fait gagner le temps de
    -- diagnostic que la tâche promet.
    detail    TEXT NOT NULL,
    cree_le   VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le    VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- Une même anomalie constatée dix fois reste une anomalie : on met à jour la
-- date au lieu d'empiler des lignes identiques à chaque ré-ingestion.
CREATE UNIQUE INDEX idx_anomalie_cle ON anomalie(projet_id, genre, code);
CREATE UNIQUE INDEX idx_anomalie_uid ON anomalie(uid);
CREATE INDEX idx_anomalie_projet     ON anomalie(projet_id, genre);
