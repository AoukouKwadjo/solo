-- Historisation des audits de structure d'une base de projet (SQLite).
-- Un snapshot = la structure (payload JSON verbatim en TEXT) capturée à une date ;
-- on n'insère que lorsqu'elle diffère du dernier snapshot. Le journal des
-- modifications est dérivé des différences entre snapshots successifs.
CREATE TABLE IF NOT EXISTS bd_audit_snapshot (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  projet_id   INTEGER      NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
  base        VARCHAR(128) NOT NULL,
  payload     TEXT         NOT NULL,
  capture_le  VARCHAR(32)  NOT NULL
);

CREATE INDEX idx_bd_audit_projet_base ON bd_audit_snapshot(projet_id, base);
