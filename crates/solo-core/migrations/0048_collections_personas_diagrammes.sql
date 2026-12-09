-- Collections `personas` et `diagramme-*` — module Persona refait, module
-- Diagrammes ajouté (2026-11-16).
--
-- Rien n'est recompilé pour les ranger : c'est la promesse de S8 (« ajouter une
-- collection en base change l'ingestion sans recompiler »), tenue par une
-- simple ligne de registre. Sans elles, `.solo/diagramme/sequence/paiement.md`
-- deviendrait un type `diagramme-sequence-paiement` — un type par fichier, que
-- l'onglet ne saurait pas lister.
--
--   .solo/personas/<corpus>.md                → personas              (cle = corpus)
--   .solo/diagramme/cas-utilisation/<x>.md    → diagramme-cas-utilisation
--   .solo/diagramme/mct/<x>.md                → diagramme-mct
--   .solo/diagramme/sequence/<x>.md           → diagramme-sequence
--   .solo/diagramme/mcd/<x>.md                → diagramme-mcd
--
-- `OR IGNORE` : une base où l'on aurait déjà déclaré l'une d'elles à la main
-- (S8 le permet) ne doit pas faire échouer le démarrage.
INSERT OR IGNORE INTO registre_entree (uid, registre, code, libelle, ordre) VALUES
  (lower(hex(randomblob(16))), 'collection', 'personas',                  'Personas',                           110),
  (lower(hex(randomblob(16))), 'collection', 'diagramme-cas-utilisation', 'Diagrammes · Cas d''utilisation',    120),
  (lower(hex(randomblob(16))), 'collection', 'diagramme-mct',             'Diagrammes · MCT',                   130),
  (lower(hex(randomblob(16))), 'collection', 'diagramme-sequence',        'Diagrammes · Séquence',              140),
  (lower(hex(randomblob(16))), 'collection', 'diagramme-mcd',             'Diagrammes · MCD',                   150);

INSERT OR IGNORE INTO registre_entree (uid, registre, code, libelle, description, ordre) VALUES
  (lower(hex(randomblob(16))), 'module', 'diagramme', 'Diagrammes',
   'Cas d''utilisation, traitements, séquences et données, décidés par Claude', 150);
