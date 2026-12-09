-- Le contexte local — tâche `intra-contexte-local`.
--
-- « Déclarer, pour un projet, **où et comment** afficher : quelles pages dans
-- quel module, quels composants dans quelle page. Il **surcharge** le contexte
-- global sans le remplacer. »
--
-- ## Ce qui distingue le local du global
--
-- Le contexte global décide **quels modules**, pour un groupe de projets, et il
-- doit changer rarement. Le local décide **où et comment**, pour un projet, et il
-- est fait pour bouger :
--
--   « D'une session à l'autre, le même projet peut légitimement présenter autre
--   chose, parce que son état a changé. C'est ce qui rend l'interface dynamique
--   au sens du cadrage — elle suit le contexte, elle n'est pas un formulaire à
--   trous. »
--
-- ## La cascade, pour la troisième fois
--
-- `projet_id NULL` = le socle, valable pour tous. Renseigné = ce projet
-- seulement, et il **masque** la ligne de socle de même code. C'est exactement
-- la cascade des voies (S23) et des vues (0039).
--
-- La nuance qui manquait aux deux précédentes : `actif`. Un projet peut vouloir
-- **retirer** une page du socle, pas seulement la remplacer. Sans cette colonne,
-- le seul moyen serait de déclarer une page vide — et une page vide n'existe pas
-- (`intra-trois-niveaux`), ce qui marcherait par accident plutôt que par
-- intention.
--
-- ## Ce que ces tables n'ont pas, et c'est délibéré
--
-- **Aucune colonne de filtre.** Un contexte de sélection instancie les feuilles
-- du graphe ; il ne peut ni ajouter, ni retirer, ni déplacer un nœud
-- (`intra-selection-etanche`). Faire dépendre la présence d'une page d'un critère
-- de sélection reviendrait à laisser un filtre redessiner une interface. La
-- garantie est ici structurelle : la colonne n'existe pas.

CREATE TABLE page_declaree (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    uid         VARCHAR(32) NOT NULL,
    module_code VARCHAR(64) NOT NULL
                REFERENCES module_graphique(code) ON DELETE CASCADE,
    code        VARCHAR(64) NOT NULL,
    titre       VARCHAR(190) NOT NULL,
    -- La position du badge sous la barre de titre.
    ordre       INTEGER NOT NULL DEFAULT 0,
    -- NULL = le socle. Renseigné = ce projet seulement.
    projet_id   BIGINT REFERENCES projet(id) ON DELETE CASCADE,
    -- Permet à un projet de **retirer** une page du socle, pas seulement de la
    -- remplacer.
    actif       INTEGER NOT NULL DEFAULT 1,
    cree_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (length(trim(code)) > 0),
    CHECK (length(trim(titre)) > 0),
    CHECK (actif IN (0, 1))
);

CREATE UNIQUE INDEX idx_page_declaree_unique
    ON page_declaree(module_code, code, COALESCE(projet_id, 0));
CREATE UNIQUE INDEX idx_page_declaree_uid ON page_declaree(uid);

CREATE TABLE page_composant (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    module_code VARCHAR(64) NOT NULL,
    page_code   VARCHAR(64) NOT NULL,
    -- Un composant **est** un sujet à montrer. La façon de le montrer n'est pas
    -- décidée ici : c'est le routage des vues qui la résoudra, au moment venu.
    sujet_code  VARCHAR(120) NOT NULL
                REFERENCES sujet_presentable(code) ON DELETE CASCADE,
    ordre       INTEGER NOT NULL DEFAULT 0,
    projet_id   BIGINT REFERENCES projet(id) ON DELETE CASCADE,
    actif       INTEGER NOT NULL DEFAULT 1,
    CHECK (actif IN (0, 1))
);

CREATE UNIQUE INDEX idx_page_composant_unique
    ON page_composant(module_code, page_code, sujet_code, COALESCE(projet_id, 0));
CREATE INDEX idx_page_composant_page
    ON page_composant(module_code, page_code, ordre);
