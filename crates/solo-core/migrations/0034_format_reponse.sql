-- Réponse de type « fichiers » — tâche d'idéation `archi-reponse-fichiers`.
--
-- « Ajouter « **fichiers** » au vocabulaire des formats de réponse, aux côtés de
-- choix, texte et échelle. Une question peut alors demander des maquettes ou des
-- documents, et **l'envoi emprunte le canal du dialogue déjà existant**. »
--
-- Jusqu'ici, une sollicitation attendait toujours du texte libre. C'était
-- suffisant pour un port ou une commande, et faux dès qu'on demande autre
-- chose : une échelle relue comme du texte accepte « à peu près sept », un choix
-- relu comme du texte accepte une option qui n'existe pas, et un fichier relu
-- comme du texte accepte un chemin qui n'a jamais atterri.
--
-- Le vocabulaire des formats vit dans le **code** (`sollicitation::FORMATS`),
-- comme les verbes (S18) et les classes d'opération (S34) : chaque format
-- suppose une manière de valider la réponse, donc du code relu. En ajouter un
-- par une ligne en base donnerait un format que personne ne sait vérifier.
--
-- ## Dette connexe, non traitée ici
--
-- La table `question` (migration 0001, dormante) porte un `CHECK` fermé sur
-- `type_reponse` qui ne connaît pas « fichiers ». La corriger demande de
-- reconstruire la table, ce que SQLite ne permet pas sans casser ses clés
-- étrangères — même situation que `ingestion.source`. La sollicitation, elle,
-- est le mécanisme **vivant** depuis S20 ; c'est elle qu'on étend.

-- Le format attendu. `texte` reste le défaut : les demandes existantes ne
-- changent pas de comportement.
ALTER TABLE sollicitation ADD COLUMN format VARCHAR(16) NOT NULL DEFAULT 'texte';

-- Les options d'un format `choix`, séparées par des `|`. Vide pour les autres.
ALTER TABLE sollicitation ADD COLUMN options TEXT NOT NULL DEFAULT '';
