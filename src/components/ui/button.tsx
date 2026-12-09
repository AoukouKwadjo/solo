import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import type { ButtonHTMLAttributes } from "react";
import { cn } from "../../lib/cn";

// Remplace le Button de flowbite-react. Les noms de props sont conservés
// (`color`, `size`, `outline`) pour que les seize appelants ne changent que
// d'import — la migration ne doit pas être aussi une réécriture des appels.

const bouton = cva(
  "inline-flex items-center justify-center gap-1.5 font-medium transition select-none " +
    "focus-visible:ring-2 focus-visible:ring-indigo-500 focus-visible:outline-none " +
    "disabled:cursor-not-allowed disabled:opacity-50",
  {
    variants: {
      color: {
        light: "border border-bord bg-surface2 text-fg hover:bg-fg/5",
        dark: "bg-fg text-bg hover:bg-fg/85",
        gray: "border border-bord bg-surface2 text-muted hover:bg-fg/5",
        indigo: "bg-indigo-600 text-white hover:bg-indigo-700",
        green: "bg-emerald-500 text-white hover:bg-emerald-600",
        success: "bg-emerald-500 text-white hover:bg-emerald-600",
        red: "bg-red-600 text-white hover:bg-red-700",
        failure: "bg-red-600 text-white hover:bg-red-700",
        warning: "bg-amber-500 text-white hover:bg-amber-600",
        purple: "bg-purple-600 text-white hover:bg-purple-700",
        info: "bg-sky-600 text-white hover:bg-sky-700",
        blue: "bg-blue-600 text-white hover:bg-blue-700",
      },
      size: {
        xs: "px-2 py-1 text-xs",
        sm: "px-3 py-1.5 text-sm",
        md: "px-4 py-2 text-sm",
        lg: "px-5 py-2.5 text-base",
      },
      outline: { true: "bg-transparent", false: "" },
    },
    // `outline` réutilise la teinte de `color` en bordure et en texte : une
    // variante composée par couleur ferait onze combinaisons à maintenir.
    compoundVariants: [
      { color: "red", outline: true, class: "border border-red-600 text-red-600 hover:bg-red-600/10" },
      { color: "failure", outline: true, class: "border border-red-600 text-red-600 hover:bg-red-600/10" },
      { color: "indigo", outline: true, class: "border border-indigo-600 text-indigo-600 hover:bg-indigo-600/10" },
      { color: "green", outline: true, class: "border border-emerald-500 text-emerald-600 hover:bg-emerald-500/10" },
      { color: "success", outline: true, class: "border border-emerald-500 text-emerald-600 hover:bg-emerald-500/10" },
      { color: "purple", outline: true, class: "border border-purple-600 text-purple-600 hover:bg-purple-600/10" },
      { color: "warning", outline: true, class: "border border-amber-500 text-amber-600 hover:bg-amber-500/10" },
      { color: "info", outline: true, class: "border border-sky-600 text-sky-600 hover:bg-sky-600/10" },
      { color: "blue", outline: true, class: "border border-blue-600 text-blue-600 hover:bg-blue-600/10" },
      { color: "dark", outline: true, class: "border border-bord text-fg hover:bg-fg/10" },
      { color: "light", outline: true, class: "border border-bord text-fg hover:bg-fg/10" },
      { color: "gray", outline: true, class: "border border-bord text-muted hover:bg-fg/10" },
    ],
    defaultVariants: { color: "light", size: "md", outline: false },
  },
);

export interface ButtonProps
  extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "color">,
    VariantProps<typeof bouton> {
  /** Rend l'enfant à la place du `<button>` (lien, div cliquable…). */
  asChild?: boolean;
}

export function Button({
  className,
  color,
  size,
  outline,
  asChild = false,
  type = "button",
  ...reste
}: ButtonProps) {
  const Composant = asChild ? Slot : "button";
  return (
    <Composant
      type={asChild ? undefined : type}
      className={cn(bouton({ color, size, outline }), className)}
      {...reste}
    />
  );
}
