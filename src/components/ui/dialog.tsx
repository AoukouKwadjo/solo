import * as Primitive from "@radix-ui/react-dialog";
import { cva, type VariantProps } from "class-variance-authority";
import { X } from "lucide-react";
import type { ComponentProps } from "react";
import { cn } from "../../lib/cn";

// Modale, sur Radix Dialog. C'est le seul composant de la couche où une erreur
// se paie cher : piège de focus, échappement, restitution du focus au
// déclencheur, `aria-modal` et libellé accessible. Réécrire ça à la main serait
// long et raté ; c'est pour ce composant précis que la dépendance existe.

export const Dialog = Primitive.Root;
export const DialogTrigger = Primitive.Trigger;
export const DialogClose = Primitive.Close;

const contenu = cva(
  "fixed left-1/2 top-1/2 z-50 flex -translate-x-1/2 -translate-y-1/2 flex-col " +
    "border border-bord bg-surface shadow-2xl focus:outline-none",
  {
    variants: {
      // `plein` est la taille des demandes groupées : beaucoup de questions,
      // leurs explications et des onglets. Elle laisse une marge visible pour
      // que la modale reste lue comme une couche, pas comme un écran.
      taille: {
        sm: "w-[min(28rem,calc(100vw-2rem))] max-h-[85vh]",
        md: "w-[min(40rem,calc(100vw-2rem))] max-h-[85vh]",
        lg: "w-[min(56rem,calc(100vw-2rem))] max-h-[88vh]",
        plein: "h-[calc(100vh-3rem)] w-[calc(100vw-3rem)]",
      },
    },
    defaultVariants: { taille: "md" },
  },
);

export interface DialogContentProps
  extends ComponentProps<typeof Primitive.Content>,
    VariantProps<typeof contenu> {
  /** Titre accessible, obligatoire : une modale sans nom est illisible au clavier. */
  titre: string;
  description?: string;
  /** Masque le titre à l'écran sans le retirer de l'arbre d'accessibilité. */
  titreVisible?: boolean;
  fermable?: boolean;
}

export function DialogContent({
  className,
  children,
  taille,
  titre,
  description,
  titreVisible = true,
  fermable = true,
  ...reste
}: DialogContentProps) {
  return (
    <Primitive.Portal>
      <Primitive.Overlay className="fixed inset-0 z-50 bg-black/50 backdrop-blur-sm" />
      <Primitive.Content className={cn(contenu({ taille }), className)} {...reste}>
        <div
          className={cn(
            "flex shrink-0 items-start gap-3 border-b border-bord px-5 py-3.5",
            !titreVisible && "sr-only",
          )}
        >
          <div className="min-w-0 flex-1">
            <Primitive.Title className="truncate text-sm font-semibold text-fg">
              {titre}
            </Primitive.Title>
            {description && (
              <Primitive.Description className="mt-0.5 text-xs text-muted">
                {description}
              </Primitive.Description>
            )}
          </div>
          {fermable && titreVisible && (
            <Primitive.Close
              aria-label="Fermer"
              className="-mr-1 shrink-0 p-1 text-muted transition hover:bg-fg/10 hover:text-fg"
            >
              <X className="h-4 w-4" />
            </Primitive.Close>
          )}
        </div>
        {children}
      </Primitive.Content>
    </Primitive.Portal>
  );
}

/** Zone défilante d'une modale. Le pied et l'en-tête ne défilent pas avec elle. */
export function DialogBody({
  className,
  ...reste
}: ComponentProps<"div">) {
  return <div className={cn("min-h-0 flex-1 overflow-y-auto px-5 py-4", className)} {...reste} />;
}

export function DialogFooter({ className, ...reste }: ComponentProps<"div">) {
  return (
    <div
      className={cn(
        "flex shrink-0 items-center justify-end gap-2 border-t border-bord px-5 py-3",
        className,
      )}
      {...reste}
    />
  );
}
