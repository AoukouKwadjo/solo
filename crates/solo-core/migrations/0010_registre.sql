-- Registre déclaratif — tâche d'idéation `archi-registre-modules`.
--
-- « Sortir des listes figées dans le code ce qui devrait être de la donnée.
-- Marketing, personas, documentation, intégration continue, conception et les
-- axes d'exploration deviennent des lignes de registre. **Les ajouter ne
-- recompile rien.** »
--
-- Une seule table pour plusieurs vocabulaires : la colonne `registre` dit
-- lequel. C'est le même choix que `type_connaissance` (décision 11 de
-- CLAUDE.md), généralisé — plutôt qu'une table par liste, qui ramènerait une
-- migration à chaque vocabulaire inventé.
--
-- `uid` : le registre est de la donnée comme le reste, donc il porte une
-- identité (`archi-id-interne`). Pas de déclencheur d'immuabilité ici : ces
-- lignes-là sont semées, pas ingérées, et leur identité n'a pas encore à
-- voyager. À revoir si le registre devient synchronisable.

CREATE TABLE registre_entree (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    uid         VARCHAR(32) NOT NULL,
    -- Quel vocabulaire : `collection`, `module`, `axe-exploration`, …
    -- Volontairement SANS CHECK : inventer un registre ne doit pas demander de
    -- migration, sinon on recrée le défaut qu'on corrige (cf. la leçon de
    -- `ingestion.source`, migration 0009).
    registre    VARCHAR(32) NOT NULL,
    code        VARCHAR(64) NOT NULL,
    libelle     VARCHAR(190),
    description TEXT,
    ordre       BIGINT NOT NULL DEFAULT 0,
    -- Désactiver plutôt que supprimer : une ligne retirée laisserait des
    -- éléments déjà ingérés sans explication.
    actif       INTEGER NOT NULL DEFAULT 1,
    cree_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE UNIQUE INDEX idx_registre_code ON registre_entree(registre, code);
CREATE UNIQUE INDEX idx_registre_uid  ON registre_entree(uid);
CREATE INDEX idx_registre_nom         ON registre_entree(registre, actif, ordre);

-- ── Registre `collection` ───────────────────────────────────────────────────
-- Dossiers dont le nom de fichier est une donnée variable (→ devient la clé).
-- Reprend EXACTEMENT la constante `COLLECTIONS` du code, qui disparaît : le
-- test de session vérifie la parité, sinon la migration changerait en silence
-- la façon dont les fichiers existants sont typés.
INSERT INTO registre_entree (uid, registre, code, libelle, ordre) VALUES
  (lower(hex(randomblob(16))), 'collection', 'activite',      'Activité',              10),
  (lower(hex(randomblob(16))), 'collection', 'audit',         'Audit',                 20),
  (lower(hex(randomblob(16))), 'collection', 'db-backup',     'Sauvegardes de base',   30),
  (lower(hex(randomblob(16))), 'collection', 'idee-ishikawa', 'Idéation · Ishikawa',   40),
  (lower(hex(randomblob(16))), 'collection', 'idee-triz',     'Idéation · TRIZ',       50),
  (lower(hex(randomblob(16))), 'collection', 'idee-how-how',  'Idéation · How-How',    60),
  (lower(hex(randomblob(16))), 'collection', 'idee-workflow', 'Idéation · Workflow',   70),
  (lower(hex(randomblob(16))), 'collection', 'idee-mindmap',  'Idéation · Mind map',   80),
  (lower(hex(randomblob(16))), 'collection', 'idee-domaines', 'Idéation · Domaines',   90),
  (lower(hex(randomblob(16))), 'collection', 'idee-techno',   'Idéation · Technologie',100);

-- ── Registre `module` ───────────────────────────────────────────────────────
-- Les dossiers de premier niveau de `.solo/`. Les cinq derniers sont ceux que
-- l'idéation nomme et qui n'existaient pas : les voilà, sans une ligne de code.
INSERT INTO registre_entree (uid, registre, code, libelle, description, ordre) VALUES
  (lower(hex(randomblob(16))), 'module', 'fiche',        'Fiche',                'Identité du projet',                          10),
  (lower(hex(randomblob(16))), 'module', 'stack',        'Technologies',         'Langages, frameworks, versions',              20),
  (lower(hex(randomblob(16))), 'module', 'architecture', 'Architecture',         'Découpage, routage, dépendances',             30),
  (lower(hex(randomblob(16))), 'module', 'db',           'Base de données',      'Schéma, migrations, sauvegardes',             40),
  (lower(hex(randomblob(16))), 'module', 'git',          'Git',                  'Branches, dépôt, intégration',                50),
  (lower(hex(randomblob(16))), 'module', 'script',       'Scripts',              'Commandes de lancement et de déploiement',    60),
  (lower(hex(randomblob(16))), 'module', 'activite',     'Activité',             'Journal de ce qui a été fait',                70),
  (lower(hex(randomblob(16))), 'module', 'audit',        'Audits',               'Écarts constatés entre le réel et la théorie',80),
  (lower(hex(randomblob(16))), 'module', 'test',         'Tests',                'Scénarios et parcours éprouvés',              90),
  (lower(hex(randomblob(16))), 'module', 'idee',         'Idéation',             'Exploration structurée d''une idée',         100),
  (lower(hex(randomblob(16))), 'module', 'marketing',    'Marketing',            'Positionnement, message, canaux',            110),
  (lower(hex(randomblob(16))), 'module', 'personas',     'Personas',             'À qui le produit s''adresse',                120),
  (lower(hex(randomblob(16))), 'module', 'documentation','Documentation',        'Ce qui explique le produit à qui l''utilise',130),
  (lower(hex(randomblob(16))), 'module', 'ci',           'Intégration continue', 'Chaînes de construction et de livraison',    140),
  (lower(hex(randomblob(16))), 'module', 'conception',   'Conception',           'Maquettes, parcours, décisions de design',   150);

-- ── Registre `axe-exploration` ──────────────────────────────────────────────
-- Les étapes de l'idéation. Elles étaient dispersées entre le code et les
-- commandes slash ; en faire de la donnée permet d'en ajouter une sans toucher
-- au binaire.
INSERT INTO registre_entree (uid, registre, code, libelle, ordre) VALUES
  (lower(hex(randomblob(16))), 'axe-exploration', 'mindmap',  'Mind map',            10),
  (lower(hex(randomblob(16))), 'axe-exploration', 'ishikawa', 'Ishikawa',            20),
  (lower(hex(randomblob(16))), 'axe-exploration', 'triz',     'TRIZ',                30),
  (lower(hex(randomblob(16))), 'axe-exploration', 'how-how',  'How-How',             40),
  (lower(hex(randomblob(16))), 'axe-exploration', 'domaines', 'Domaines',            50),
  (lower(hex(randomblob(16))), 'axe-exploration', 'workflow', 'Workflow',            60),
  (lower(hex(randomblob(16))), 'axe-exploration', 'techno',   'Technologie',         70);
