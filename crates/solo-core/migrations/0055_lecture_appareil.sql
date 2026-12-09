-- Le téléphone **lit** les secrets du coffre, à la demande (décidé le
-- 2026-12-05 : le développeur n'a pas toujours son PC, et oublie ses
-- identifiants).
--
-- `appareil.cle_lecture` : la clé publique RSA (SPKI, base64) que l'appareil a
-- créée dans son Keystore, utilisable seulement après l'empreinte ou le code de
-- l'appareil. Un secret ne lui est rendu que **scellé** pour elle
-- (`vault::lecture`). Sans clé enregistrée, l'appareil ne lit rien.
--
-- `vault_secret.machine_seulement` : une clé qui ne sort jamais de la machine,
-- même scellée. Par défaut, toutes peuvent être lues.
ALTER TABLE appareil ADD COLUMN cle_lecture TEXT;
ALTER TABLE vault_secret ADD COLUMN machine_seulement INTEGER NOT NULL DEFAULT 0;
