-- Budget d'émission des sollicitations — tâche `archi-budget-sollicitation`.
--
-- « Borner le nombre d'**interruptions par unité de temps**. Au-delà du budget,
-- les sollicitations ne disparaissent pas : elles sont triées, les plus urgentes
-- passent, les autres attendent ou rejoignent un endroit consultable à la
-- demande. »
--
-- Une colonne, et elle dit tout : **poser une question n'est pas interrompre**.
-- Une demande peut naître (`cree_le`) sans que personne ne soit dérangé ; elle
-- devient une interruption au moment où elle est **présentée** (`emise_le`).
-- C'est cette date-là que le budget compte.
--
-- Sans la distinction, préparer une recette qui manque de six ingrédients
-- consommerait six interruptions d'un coup, alors que personne n'a encore rien
-- vu — et le budget se viderait au moment le moins utile.
--
-- NULL = jamais présentée. Elle est ouverte, consultable, et elle attend.

ALTER TABLE sollicitation ADD COLUMN emise_le VARCHAR(32);

-- Le budget se lit sur une fenêtre glissante : on interroge par date d'émission.
CREATE INDEX idx_sollicitation_emise ON sollicitation(emise_le);
