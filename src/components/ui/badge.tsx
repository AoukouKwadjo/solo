import { cva, type VariantProps } from "class-variance-authority";
import type { HTMLAttributes } from "react";
import { cn } from "../../lib/cn";

// Remplace le Badge de flowbite-react, mêmes noms de props (`color`, `size`).
// Le badge est le cran « mention » de l'échelle de dégradation : c'est la forme
// la moins chère en attention, donc celle qui doit rester la plus sobre.

const badge = cva(
  "inline-flex items-center gap-1 px-2 py-0.5 font-medium whitespace-nowrap",
  {
    variants: {
      color: {
        gray: "bg-fg/10 text-muted",
        indigo: "bg-indigo-500/15 text-indigo-600 dark:text-indigo-300",
        purple: "bg-purple-500/15 text-purple-600 dark:text-purple-300",
        info: "bg-sky-500/15 text-sky-600 dark:text-sky-300",
        success: "bg-emerald-500/15 text-emerald-600 dark:text-emerald-300",
        green: "bg-emerald-500/15 text-emerald-600 dark:text-emerald-300",
        warning: "bg-amber-500/15 text-amber-600 dark:text-amber-300",
        failure: "bg-red-500/15 text-red-600 dark:text-red-300",
        red: "bg-red-500/15 text-red-600 dark:text-red-300",
      },
      size: { sm: "text-[11px]", md: "text-xs" },
    },
    defaultVariants: { color: "gray", size: "md" },
  },
);

export interface BadgeProps
  extends Omit<HTMLAttributes<HTMLSpanElement>, "color">,
    VariantProps<typeof badge> {}

export function Badge({ className, color, size, ...reste }: BadgeProps) {
  return <span className={cn(badge({ color, size }), className)} {...reste} />;
}
