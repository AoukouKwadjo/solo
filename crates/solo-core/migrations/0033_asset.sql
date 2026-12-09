-- Fichier confié rangé dans le projet — tâche `archi-fichier-depot`.
--
-- « Faire atterrir tout fichier confié dans les **ressources du projet** — un
-- emplacement déjà prévu par le contrat — et le pousser vers son **dépôt**, qui
-- devient sa référence en ligne. Le projet en devient propriétaire, donc la
-- règle « **par référence, jamais par copie** » s'applique de nouveau sans
-- exception. Le modèle ne connaît qu'**un seul état** d'un asset. »
--
-- ## Ce que cette table ne contient pas
--
-- **Les octets.** C'est tout l'objet de la tâche, et c'est la décision n° 7 du
-- projet, énoncée dès le premier jour : « les fichiers sont une source de
-- données — par référence, jamais par copie ». La table `media` (migration 0002)
-- avait dérogé en stockant du base64 ; elle reste pour les icônes, classée
-- **binaire** au sens de S41, et n'est plus la voie des fichiers confiés.
--
-- Ici : un chemin **relatif au projet**, un nom, un type, une taille, une
-- empreinte. De quoi décrire, retrouver, et constater qu'un fichier a changé —
-- rien de plus.
--
-- ## Un seul état
--
-- L'unicité porte sur `(projet_id, chemin)`. Il n'y a pas d'historique d'asset,
-- et c'est délibéré : le modèle en connaît un seul état. C'est aussi ce qui rend
-- `archi-extraction-utile` dangereux sans garde-fou — remplacer sans validation
-- transformerait un gain de place en perte définitive.

CREATE TABLE asset (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    uid       VARCHAR(32) NOT NULL,
    projet_id BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    -- Le nom d'usage, tel que la personne l'a confié.
    nom       VARCHAR(190) NOT NULL,
    -- **Relatif au projet**, toujours : un chemin absolu ne veut rien dire sur
    -- une autre machine, et l'asset voyage avec le projet (S41).
    chemin    VARCHAR(400) NOT NULL,
    type_mime VARCHAR(120) NOT NULL DEFAULT '',
    taille    INTEGER NOT NULL DEFAULT 0,
    -- De quoi constater qu'un fichier a changé sans le relire entièrement.
    empreinte VARCHAR(64) NOT NULL DEFAULT '',
    -- D'où il vient (vocabulaire ouvert de `archi-id-provenance`).
    source    VARCHAR(32) NOT NULL DEFAULT 'depot',
    -- `local` = il n'est que sur cette machine ; `au-depot` = le dépôt en est la
    -- référence en ligne. Un projet sans dépôt reste `local`, **et le dit**.
    etat      VARCHAR(16) NOT NULL DEFAULT 'local'
              CHECK (etat IN ('local', 'au-depot')),
    -- Pourquoi il en est là — surtout quand il n'a pas pu être poussé.
    parce_que TEXT NOT NULL DEFAULT '',
    cree_le   VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le    VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (taille >= 0)
);

-- **Un seul état** : un chemin, une ligne.
CREATE UNIQUE INDEX idx_asset_unique ON asset(projet_id, chemin);
CREATE UNIQUE INDEX idx_asset_uid    ON asset(uid);
