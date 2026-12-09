-- La file des commandes proposées par un appareil, en attente de confirmation
-- sur la machine.
--
-- Un téléphone jumelé ne fait rien sur la machine : il n'a ni runner, ni disque,
-- ni coffre (profil `appareil`). Il peut en revanche **proposer** un geste —
-- lancer le projet, committer, pousser, ouvrir un terminal — qui attend ici que
-- quelqu'un, devant la machine, le confirme ou le refuse (`security.md` §6).
--
-- Distincte de `action_deportee` (S48) : celle-ci porte une **recette** à
-- confier à un agent capable ; celle-ci porte une **commande du contrat** telle
-- que l'appareil l'aurait appelée, et un humain entre les deux.

CREATE TABLE commande_en_attente (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    -- L'appareil qui l'a proposée. Le nom est recopié : un appareil révoqué
    -- puis oublié ne doit pas rendre la ligne anonyme.
    appareil_id INTEGER REFERENCES appareil(id) ON DELETE SET NULL,
    appareil    VARCHAR(190) NOT NULL,
    -- Le projet d'où le geste a été fait, s'il y en a un : Historique montre la
    -- file de son projet.
    projet_id   BIGINT REFERENCES projet(id) ON DELETE CASCADE,
    commande    VARCHAR(64) NOT NULL,
    -- Les arguments, en JSON, tels qu'envoyés : c'est exactement eux qui seront
    -- exécutés, et exactement eux que la confirmation montre.
    arguments   TEXT NOT NULL DEFAULT '{}',
    -- Ce que la personne a voulu faire, dit par l'interface (« Pousser »).
    libelle     VARCHAR(190) NOT NULL,
    -- La capacité qui manquait sur l'appareil (`runner`, `disque`).
    capacite    VARCHAR(32) NOT NULL,
    statut      VARCHAR(16) NOT NULL DEFAULT 'a-confirmer'
                CHECK (statut IN ('a-confirmer', 'refusee', 'executee', 'echouee')),
    resultat    TEXT NOT NULL DEFAULT '',
    cree_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    decide_le   VARCHAR(32)
);

CREATE INDEX idx_commande_en_attente_file ON commande_en_attente(statut, id);
