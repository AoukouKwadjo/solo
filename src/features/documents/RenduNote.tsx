import { Markdown } from "../../components/Markdown";
import { ApercuBloc } from "./editeur/ApercuBloc";
import { trouverBlocs } from "./editeur/blocs";

/** Une note en lecture : le markdown, et chaque bloc `:::` rendu par Solo —
 *  sans charger l'éditeur. */
export function RenduNote({ corps }: { corps: string }) {
  const blocs = trouverBlocs(corps);
  const morceaux: { cle: string; texte: string; type?: string }[] = [];
  let pos = 0;
  for (const b of blocs) {
    if (b.de > pos) morceaux.push({ cle: `t${pos}`, texte: corps.slice(pos, b.de) });
    morceaux.push({ cle: `b${b.de}`, texte: b.texte, type: b.type });
    pos = b.a;
  }
  if (pos < corps.length) morceaux.push({ cle: `t${pos}`, texte: corps.slice(pos) });

  return (
    <div className="space-y-3">
      {morceaux.map((m) =>
        m.type ? (
          <div key={m.cle} className="rounded-lg border border-bord p-2">
            <ApercuBloc texte={m.texte} type={m.type} />
          </div>
        ) : m.texte.trim() ? (
          <Markdown key={m.cle}>{m.texte}</Markdown>
        ) : null,
      )}
    </div>
  );
}
