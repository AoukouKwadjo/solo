-- Troisième issue : déporter vers un agent capable — `archi-action-deportee`.
--
-- « Corriger la déclaration de capacités, qui n'offre qu'activer ou masquer. Une
-- action que l'appareil courant ne sait pas exécuter est **déposée en file** à
-- destination d'un agent capable, et la personne est prévenue à l'aboutissement.
-- **Le masquage devient l'exception**, réservé à ce qu'aucun agent connu ne peut
-- faire. Reste le coût réel du principe : **savoir quel agent est capable et
-- joignable**, sans quoi le déport ne promet que la mise en attente. »
--
-- Deux tables, parce que la dernière phrase en exige deux : une file ne suffit
-- pas si personne ne sait à qui elle s'adresse.

-- ── Qui existe, et de quoi il est capable ───────────────────────────────────
--
-- La liste des capacités est un **texte**, pas trois colonnes : en ajouter une
-- ne doit pas demander de migration, et un agent d'une version plus récente doit
-- pouvoir en annoncer une que celui-ci ne connaît pas encore.
--
-- `dernier_contact` est la moitié « joignable ». Sans elle, on déporterait vers
-- un agent éteint depuis trois semaines en croyant avoir résolu le problème.
CREATE TABLE agent_connu (
    uid             VARCHAR(64) PRIMARY KEY,
    nom             VARCHAR(190) NOT NULL,
    -- `machine` ou `en-ligne` — le vocabulaire de `archi-capacites` (S4).
    deploiement     VARCHAR(32) NOT NULL,
    -- `runner,coffre,disque` — ce que cet agent-là sait faire.
    capacites       TEXT NOT NULL DEFAULT '',
    dernier_contact VARCHAR(32),
    cree_le         VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- ── Ce qui attend un agent capable ──────────────────────────────────────────
--
-- `annoncee` porte la promesse « la personne est prévenue à l'aboutissement ».
-- Une action aboutie mais non annoncée est un travail fait dont personne ne sait
-- rien — ce qui, du point de vue de l'utilisateur, ne vaut pas mieux qu'un échec.
CREATE TABLE action_deportee (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    uid        VARCHAR(32) NOT NULL,
    projet_id  BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    recette    VARCHAR(64) NOT NULL,
    -- La capacité qui manquait **ici**, et qu'il faut trouver ailleurs.
    capacite   VARCHAR(32) NOT NULL,
    -- L'agent visé au moment du dépôt, s'il en existait un de connu.
    agent      VARCHAR(64),
    statut     VARCHAR(16) NOT NULL DEFAULT 'en-attente'
               CHECK (statut IN ('en-attente', 'prise', 'aboutie', 'echouee')),
    resultat   TEXT NOT NULL DEFAULT '',
    parce_que  TEXT NOT NULL DEFAULT '',
    -- 0 tant que personne n'a été prévenu de l'aboutissement.
    annoncee   INTEGER NOT NULL DEFAULT 0 CHECK (annoncee IN (0, 1)),
    cree_le    VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE UNIQUE INDEX idx_action_deportee_uid ON action_deportee(uid);
CREATE INDEX idx_action_deportee_file       ON action_deportee(statut, id);
CREATE INDEX idx_action_deportee_projet     ON action_deportee(projet_id, statut);
