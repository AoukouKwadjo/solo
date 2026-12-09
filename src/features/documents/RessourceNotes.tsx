import { usePageRessource } from "../../stores/ressource";
import { ListeNotes } from "./ListeNotes";
import { PageNote } from "./PageNote";
import { VoirNote } from "./VoirNote";

/** Documents › Notes : **un** onglet, plusieurs pages — liste, voir, créer,
 *  modifier — comme une ressource Filament. La page courante est gardée par
 *  `stores/ressource.ts`, si bien qu'une mention `[[code]]` ouvre la bonne. */
export function RessourceNotes({ projetId }: { projetId: number }) {
  const [page, aller] = usePageRessource(projetId, "notes");
  const liste = () => aller({ page: "liste" });

  switch (page.page) {
    case "liste":
      return (
        <ListeNotes
          projetId={projetId}
          onVoir={(id) => aller({ page: "voir", id })}
          onCreer={() => aller({ page: "creer" })}
        />
      );
    case "voir":
      return (
        <VoirNote
          projetId={projetId}
          code={page.id}
          onRetour={liste}
          onModifier={() => aller({ page: "modifier", id: page.id })}
        />
      );
    case "creer":
    case "modifier":
      return (
        <PageNote
          projetId={projetId}
          code={page.page === "modifier" ? page.id : null}
          onRetour={liste}
          onVoir={(id) => aller({ page: "voir", id })}
          onCreee={(id) => aller({ page: "modifier", id })}
        />
      );
  }
}
