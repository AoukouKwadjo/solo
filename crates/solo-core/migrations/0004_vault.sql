-- Vault : secrets chiffrés (AES-256-GCM). La base garde la **référence** (projet,
-- clé, libellé) en clair ; la **valeur** n'est stockée que chiffrée (nonce +
-- ciphertext base64). La clé maître vit dans le keyring OS, jamais ici.
CREATE TABLE vault_secret (
  id         INTEGER      PRIMARY KEY AUTOINCREMENT,
  projet_id  INTEGER      NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
  cle        VARCHAR(190) NOT NULL,   -- nom du secret (ex : DB_PASSWORD)
  libelle    TEXT,
  nonce      TEXT         NOT NULL,   -- base64 (96 bits)
  chiffre    TEXT         NOT NULL,   -- base64 (ciphertext AES-256-GCM)
  cree_le    VARCHAR(32)  NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  maj_le     VARCHAR(32)  NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (projet_id, cle)
);

CREATE INDEX idx_vault_projet ON vault_secret(projet_id);
