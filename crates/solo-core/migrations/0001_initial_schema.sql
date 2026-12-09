-- Solo — schéma initial (SQLite).
-- Voir .claude/design/data-model.md pour le dictionnaire et les décisions.
-- Horodatages : TEXT ISO-8601 UTC, défaut via strftime('…','now').
-- Clés étrangères actives via PRAGMA foreign_keys=ON (posé sur la connexion).

-- ─────────────────────────────────────────────────────────────────────────────
-- Domaine 0 — Connaissance ingérée (cœur)
-- ─────────────────────────────────────────────────────────────────────────────

CREATE TABLE type_connaissance (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    code        VARCHAR(190) NOT NULL UNIQUE,
    libelle     TEXT NOT NULL,
    rendu_hint  TEXT,
    description TEXT
);

-- ─────────────────────────────────────────────────────────────────────────────
-- Domaine 1 — Projets
-- ─────────────────────────────────────────────────────────────────────────────

CREATE TABLE projet (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    nom                  TEXT NOT NULL,
    chemin               VARCHAR(700) NOT NULL UNIQUE,
    type                 TEXT,
    etat                 VARCHAR(16) NOT NULL DEFAULT 'candidat'
                              CHECK (etat IN ('candidat','actif','en_pause','termine','archive')),
    source_detection     VARCHAR(16) NOT NULL CHECK (source_detection IN ('scan','manuel')),
    description          TEXT,
    derniere_activite_le VARCHAR(32),
    cree_le              VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le               VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE tag (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    libelle   VARCHAR(190) NOT NULL UNIQUE,
    categorie TEXT
);

CREATE TABLE projet_tag (
    projet_id BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    tag_id    BIGINT NOT NULL REFERENCES tag(id)    ON DELETE CASCADE,
    PRIMARY KEY (projet_id, tag_id)
);

-- ─────────────────────────────────────────────────────────────────────────────
-- Domaine 0 (suite) — ingestion & éléments (réfèrent projet)
-- ─────────────────────────────────────────────────────────────────────────────

CREATE TABLE ingestion (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    projet_id    BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    source       VARCHAR(16) NOT NULL CHECK (source IN ('claude_mcp','manuel','scan')),
    format       TEXT,
    charge_brute MEDIUMTEXT,
    statut       VARCHAR(16) NOT NULL CHECK (statut IN ('recu','structure','erreur')),
    recue_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE element_connaissance (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    projet_id    BIGINT NOT NULL REFERENCES projet(id)               ON DELETE CASCADE,
    ingestion_id BIGINT          REFERENCES ingestion(id)            ON DELETE SET NULL,
    type_id      BIGINT NOT NULL REFERENCES type_connaissance(id)    ON DELETE RESTRICT,
    parent_id    BIGINT          REFERENCES element_connaissance(id) ON DELETE CASCADE,
    cle          VARCHAR(190),
    valeur       MEDIUMTEXT NOT NULL,
    ordre        BIGINT,
    cree_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le       VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE INDEX idx_element_projet    ON element_connaissance(projet_id);
CREATE INDEX idx_element_type      ON element_connaissance(type_id);
CREATE INDEX idx_element_parent    ON element_connaissance(parent_id);
CREATE INDEX idx_element_ingestion ON element_connaissance(ingestion_id);
CREATE INDEX idx_ingestion_projet  ON ingestion(projet_id);

-- ─────────────────────────────────────────────────────────────────────────────
-- Domaine 2 — Tâches (≈ commits git ; git porte le versioning)
-- ─────────────────────────────────────────────────────────────────────────────

CREATE TABLE tache (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    projet_id    BIGINT NOT NULL REFERENCES projet(id)    ON DELETE CASCADE,
    ingestion_id BIGINT          REFERENCES ingestion(id) ON DELETE SET NULL,
    titre        TEXT NOT NULL,
    description  TEXT,
    statut       VARCHAR(16) NOT NULL DEFAULT 'a_faire'
                      CHECK (statut IN ('a_faire','en_cours','fait','annule')),
    priorite     BIGINT,
    ordre        BIGINT,
    git_ref      TEXT,
    echeance_le  VARCHAR(32),
    cree_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le       VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE INDEX idx_tache_projet    ON tache(projet_id, statut);
CREATE INDEX idx_tache_ingestion ON tache(ingestion_id);

CREATE TABLE tache_dependance (
    tache_source_id BIGINT NOT NULL REFERENCES tache(id) ON DELETE CASCADE,
    tache_cible_id  BIGINT NOT NULL REFERENCES tache(id) ON DELETE CASCADE,
    type            VARCHAR(20) NOT NULL CHECK (type IN ('bloque','decoule_de','lie')),
    PRIMARY KEY (tache_source_id, tache_cible_id, type)
);

-- ─────────────────────────────────────────────────────────────────────────────
-- Domaine 3 — Fichiers (référence seule, aucun contenu)
-- ─────────────────────────────────────────────────────────────────────────────

CREATE TABLE fichier (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    projet_id    BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    chemin       VARCHAR(500) NOT NULL,
    role         VARCHAR(24) NOT NULL
                      CHECK (role IN ('source_custom','genere','contexte_guidage','config','autre')),
    raison_suivi TEXT,
    genere       TINYINT NOT NULL DEFAULT 0 CHECK (genere IN (0,1)),
    maj_le       VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    UNIQUE (projet_id, chemin)
);

CREATE INDEX idx_fichier_projet ON fichier(projet_id);

-- ─────────────────────────────────────────────────────────────────────────────
-- Domaine 4 — Apps / Outils (Claude = une app)
-- ─────────────────────────────────────────────────────────────────────────────

CREATE TABLE app (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    nom         VARCHAR(190) NOT NULL UNIQUE,
    type        VARCHAR(16) NOT NULL
                     CHECK (type IN ('editeur','runtime','initializer','cli_ia','serveur','autre')),
    commande    TEXT,
    description TEXT
);

CREATE TABLE app_installation (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    app_id     BIGINT NOT NULL UNIQUE REFERENCES app(id) ON DELETE CASCADE,
    installee  TINYINT NOT NULL DEFAULT 0 CHECK (installee IN (0,1)),
    version    TEXT,
    chemin     TEXT,
    detecte_le VARCHAR(32)
);

CREATE TABLE projet_app (
    projet_id BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    app_id    BIGINT NOT NULL REFERENCES app(id)    ON DELETE CASCADE,
    role      VARCHAR(16) CHECK (role IN ('requis','optionnel')),
    PRIMARY KEY (projet_id, app_id)
);

-- ─────────────────────────────────────────────────────────────────────────────
-- Domaine 5 — Interaction & méta
-- ─────────────────────────────────────────────────────────────────────────────

CREATE TABLE session (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    projet_id BIGINT REFERENCES projet(id) ON DELETE SET NULL,
    debut_le  VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    fin_le    VARCHAR(32),
    resume    TEXT,
    cree_le   VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE INDEX idx_session_projet ON session(projet_id);

CREATE TABLE lancement (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    app_id        BIGINT NOT NULL REFERENCES app(id)     ON DELETE RESTRICT,
    projet_id     BIGINT          REFERENCES projet(id)  ON DELETE SET NULL,
    session_id    BIGINT          REFERENCES session(id) ON DELETE SET NULL,
    objectif      TEXT,
    statut        VARCHAR(16) NOT NULL CHECK (statut IN ('lance','termine','echoue')),
    retour_resume TEXT,
    lance_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    fin_le        VARCHAR(32)
);

CREATE INDEX idx_lancement_projet ON lancement(projet_id);
CREATE INDEX idx_lancement_app    ON lancement(app_id);

CREATE TABLE checkin (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id       BIGINT REFERENCES session(id) ON DELETE SET NULL,
    projet_choisi_id BIGINT REFERENCES projet(id)  ON DELETE SET NULL,
    le               VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE question (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    libelle      TEXT NOT NULL,
    type_reponse VARCHAR(16) NOT NULL
                      CHECK (type_reponse IN ('choix_unique','choix_multiple','texte','echelle','booleen')),
    contexte     TEXT,
    active       TINYINT NOT NULL DEFAULT 1 CHECK (active IN (0,1))
);

CREATE TABLE option_question (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    question_id BIGINT NOT NULL REFERENCES question(id) ON DELETE CASCADE,
    libelle     TEXT NOT NULL,
    valeur      TEXT,
    ordre       BIGINT
);

CREATE TABLE reponse (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    checkin_id   BIGINT NOT NULL REFERENCES checkin(id)         ON DELETE CASCADE,
    question_id  BIGINT NOT NULL REFERENCES question(id)        ON DELETE RESTRICT,
    option_id    BIGINT          REFERENCES option_question(id) ON DELETE SET NULL,
    valeur_texte TEXT,
    cree_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE INDEX idx_reponse_checkin ON reponse(checkin_id);

CREATE TABLE proposition (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    checkin_id BIGINT NOT NULL REFERENCES checkin(id) ON DELETE CASCADE,
    projet_id  BIGINT NOT NULL REFERENCES projet(id)  ON DELETE CASCADE,
    score      DOUBLE,
    rang       BIGINT,
    choisi     TINYINT NOT NULL DEFAULT 0 CHECK (choisi IN (0,1)),
    UNIQUE (checkin_id, projet_id)
);

CREATE INDEX idx_proposition_checkin ON proposition(checkin_id);

-- ─────────────────────────────────────────────────────────────────────────────
-- Domaine 6 — Credentials (référence ; valeur dans le vault)
-- ─────────────────────────────────────────────────────────────────────────────

CREATE TABLE credential (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    projet_id       BIGINT REFERENCES projet(id) ON DELETE CASCADE,
    type            VARCHAR(32) NOT NULL
                         CHECK (type IN ('identifiant_mot_de_passe','variable_env','cle_service','info_service')),
    libelle         TEXT NOT NULL,
    service_externe TEXT,
    reference_vault TEXT NOT NULL,
    cree_le         VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le          VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE INDEX idx_credential_projet ON credential(projet_id);
