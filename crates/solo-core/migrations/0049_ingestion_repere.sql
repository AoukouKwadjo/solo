-- Le repère d'origine sur chaque ingestion — versions de la fiche projet
-- (2026-12-02).
--
-- `ingestion.charge_brute` garde depuis le premier jour le contenu de chaque
-- entrée (décision n° 11 : « pour pouvoir re-structurer si le vocabulaire
-- évolue »). Il manquait de quoi dire **de quel fichier** venait cette charge :
-- le repère vit sur l'élément depuis S6, et l'élément ne pointe que vers la
-- dernière ingestion qui l'a écrit. Sans cette colonne, l'historique d'un
-- fichier existe en base mais ne se retrouve pas.
--
-- Facultatif, comme `element_connaissance.repere_origine` : une saisie ou une
-- ligne de tableur n'a pas de repère, et on n'en invente pas.
ALTER TABLE ingestion ADD COLUMN repere TEXT;

CREATE INDEX idx_ingestion_repere ON ingestion(projet_id, repere);

-- Le passé : seules les ingestions encore désignées par un élément racine
-- retrouvent leur repère. Les autres restent sans — on ne devine pas d'où
-- venait une charge à partir de son contenu.
UPDATE ingestion
   SET repere = (
     SELECT e.repere_origine
       FROM element_connaissance e
      WHERE e.ingestion_id = ingestion.id
        AND e.parent_id IS NULL
        AND e.repere_origine IS NOT NULL
      LIMIT 1
   )
 WHERE repere IS NULL;
