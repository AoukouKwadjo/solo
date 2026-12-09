-- Les appareils jumelés — accès mobile par Tailscale (2026-12-03).
--
-- Un téléphone joint l'agent de la machine par le réseau privé Tailscale. Il ne
-- reçoit jamais le jeton maître (celui de `/contexte`, qui ouvre tout) : chacun
-- a **son** jeton, montré une seule fois dans un QR code, et révocable seul.
--
-- On ne garde que l'**empreinte** SHA-256 du jeton, jamais le jeton : la base
-- est en clair (décision n° 3), et une copie de `solo.db` ne doit pas suffire à
-- se faire passer pour un appareil (security.md §1).
--
-- `vu_le` dit si un appareil sert encore ; `revoque_le` le retire sans effacer
-- la trace qu'il a existé. La porte réseau de l'agent ne s'ouvre que s'il reste
-- au moins un appareil non révoqué.
CREATE TABLE appareil (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    nom             VARCHAR(190) NOT NULL,
    empreinte_jeton VARCHAR(64) NOT NULL UNIQUE,
    cree_le         VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    vu_le           VARCHAR(32),
    revoque_le      VARCHAR(32)
);
