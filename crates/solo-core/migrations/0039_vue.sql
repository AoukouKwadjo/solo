-- La table de routage des vues — tâche `intra-vue-table`.
--
-- « Déclarer, pour un sujet, **quelles vues savent le montrer** : un genre de
-- vue pris dans un registre ouvert, une cible opaque au cœur — le nom d'un
-- composant, que seul celui qui l'a écrit sait relire —, deux coûts sur une même
-- échelle, une portée globale ou locale, et la capacité que le client doit
-- posséder pour rendre cette forme. »
--
-- ## La pièce centrale
--
-- Elle est au routage des **vues** ce que `fournisseur` (migration 0014) est au
-- routage des **valeurs**. La ressemblance n'est pas une coïncidence de style :
-- c'est le même problème. « Par où obtenir cette valeur ? » et « par où montrer
-- ce sujet ? » se répondent avec les mêmes pièces — plusieurs candidats, deux
-- coûts non sommables, une portée en cascade, un moment qui tranche.
--
-- L'échelle des coûts est **identique** à celle de `fournisseur` (0..3), et ce
-- n'est pas cosmétique : c'est ce qui permet à `fournisseur::ordre_couts` d'être
-- réutilisée telle quelle (`intra-ordre-partage`). Deux échelles auraient rendu
-- le partage impossible et obligé à écrire une seconde règle.
--
-- ## Les deux coûts, ici
--
--   * `cout_rendu`     — ce que coûte à **la machine** de produire cette forme.
--                        Un badge est gratuit, un graphe de cent nœuds ne l'est
--                        pas. C'est l'homologue de `cout_machine`.
--   * `cout_attention` — ce que coûte à **la personne** de la lire. Un tableau
--                        de deux cents lignes est cher, une phrase ne l'est pas.
--
-- Ils ne s'additionnent jamais **entre eux**. Ils s'additionnent en revanche
-- **dans leur dimension** quand un agencement réunit plusieurs vues — c'est la
-- précision apportée par `intra-ordre-partage`, et elle est ce qui rend le
-- calcul du graphe possible.
--
-- ## La cible est opaque
--
-- Le cœur ne sait pas ce qu'est `carte-graphe` ou `tableau-dense`. Il transporte
-- un nom, exactement comme il transporte le nom d'un verbe sans savoir comment
-- l'agent l'exécute. C'est ce qui rend **le client remplaçable** : deux clients
-- peuvent servir les mêmes noms avec des composants différents, et c'est la
-- condition pour que la même interface tourne dans la fenêtre et dans un
-- navigateur.
--
-- ## Deux colonnes en avance, et pourquoi
--
-- `synthese` et `cible_brut` sont posées ici sans être encore contraintes. Elles
-- appartiennent à `intra-arete-vers-le-brut`, deux tâches plus loin, dont la
-- forme est déjà décidée par l'idéation. Les poser maintenant évite un
-- `ALTER TABLE` sur une table centrale ; la contrainte, elle, viendra avec la
-- tâche qui la justifie.

CREATE TABLE vue (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    uid        VARCHAR(32) NOT NULL,
    -- Ce qu'elle montre. Refusé à l'écriture s'il n'est pas déclaré
    -- (`intra-sujet-vocabulaire`) : une vue qui désigne un sujet inexistant ne
    -- montrerait rien, sans erreur.
    sujet_code VARCHAR(120) NOT NULL
               REFERENCES sujet_presentable(code) ON DELETE CASCADE,
    -- Comment elle le montre : `diagramme`, `tableau`, `badge`, `explication`,
    -- `carte`… Vocabulaire **ouvert**, registre `genre-vue`.
    genre      VARCHAR(64) NOT NULL,
    -- Le nom du composant. **Opaque au cœur** : seul le client sait le relire.
    cible      VARCHAR(190) NOT NULL,
    -- Même échelle que `fournisseur`, et pour la même raison :
    --   0 = gratuit · 1 = négligeable · 2 = sensible · 3 = cher
    cout_rendu     INTEGER NOT NULL,
    cout_attention INTEGER NOT NULL,
    -- Portée : NULL = le socle, tous projets. Renseigné = ce projet seulement.
    -- Cascade identique à celle des voies (S23) : à genre égal, la vue du projet
    -- **masque** celle du socle pour ce projet-là, sans l'effacer ailleurs.
    projet_id  BIGINT REFERENCES projet(id) ON DELETE CASCADE,
    -- Ce que le client doit savoir faire pour rendre cette forme. Opaque au
    -- cœur, comme la cible : c'est l'appelant qui fournit ce qu'il sait faire.
    capacite_requise VARCHAR(64),
    -- Le moment où la montrer est **opportun** — la troisième dimension de
    -- `intra-vue-moment`. NULL = toujours. Une information juste au mauvais
    -- moment est du bruit.
    moment_opportun  VARCHAR(16),
    -- Vraie si la vue **résume** : explication, agrégat, visualisation. Une
    -- synthèse devra mener à sa source (`intra-arete-vers-le-brut`).
    synthese   INTEGER NOT NULL DEFAULT 0,
    -- Vers quelle vue brute cette synthèse mène. Contrainte posée par
    -- `intra-arete-vers-le-brut`, pas ici.
    cible_brut VARCHAR(190),
    actif      INTEGER NOT NULL DEFAULT 1,
    cree_le    VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (cout_rendu     BETWEEN 0 AND 3),
    CHECK (cout_attention BETWEEN 0 AND 3),
    CHECK (length(trim(genre)) > 0),
    CHECK (length(trim(cible)) > 0)
);

-- Un même (sujet, genre, cible, portée) ne se déclare qu'une fois : deux lignes
-- identiques aux coûts différents seraient deux avis sans arbitre. C'est
-- exactement la contrainte de `fournisseur`, portée d'une colonne de plus.
CREATE UNIQUE INDEX idx_vue_unique
    ON vue(sujet_code, genre, cible, COALESCE(projet_id, 0));
CREATE UNIQUE INDEX idx_vue_uid ON vue(uid);
CREATE INDEX idx_vue_sujet ON vue(sujet_code, actif);

-- ── Registre `genre-vue` ────────────────────────────────────────────────────
-- Cinq genres pour démarrer, et le registre reste ouvert : en inventer un
-- sixième est une ligne en base, pas une recompilation. C'est tout l'objet de
-- `archi-registre-modules` (S8), appliqué à la présentation.
INSERT INTO registre_entree (uid, registre, code, libelle, description, ordre)
VALUES
  (lower(hex(randomblob(16))), 'genre-vue', 'mention',
   'Mention', 'Dire que la chose existe. Le plancher : presque gratuit dans les deux dimensions.', 0),
  (lower(hex(randomblob(16))), 'genre-vue', 'valeur',
   'Valeur', 'La donnée telle quelle — un nombre, un état, une date.', 1),
  (lower(hex(randomblob(16))), 'genre-vue', 'tableau',
   'Tableau', 'La forme brute : exhaustive, chère en attention, et la source vers laquelle toute synthèse doit mener.', 2),
  (lower(hex(randomblob(16))), 'genre-vue', 'explication',
   'Explication', 'Du texte qui dit ce que la donnée signifie. Lossy par nature, donc toujours reliée à sa source.', 3),
  (lower(hex(randomblob(16))), 'genre-vue', 'visualisation',
   'Visualisation', 'Diagramme, graphe, carte. Chère à rendre, bon marché à lire — le meilleur rapport quand la machine suit.', 4);
