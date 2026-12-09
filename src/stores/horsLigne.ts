import { create } from "zustand";

/** La copie de la base gardée par l'app du téléphone (`src-mobile`). */
export interface EtatCopie {
  /** Reçue à (millisecondes depuis l'époque Unix). */
  le: number;
  /** Octets. */
  taille: number;
}

interface EtatHorsLigne {
  /** La dernière réponse est venue de la copie : la machine ne répondait pas. */
  horsLigne: boolean;
  copie: EtatCopie | null;
  /** Une copie est en train d'arriver. */
  enCours: boolean;
  servi: (depuisLaCopie: boolean) => void;
  definirCopie: (copie: EtatCopie | null) => void;
  definirEnCours: (enCours: boolean) => void;
}

/** Hors connexion, au téléphone : d'où viennent les données affichées, et de
 *  quand date la copie. */
export const useHorsLigneStore = create<EtatHorsLigne>((set, get) => ({
  horsLigne: false,
  copie: null,
  enCours: false,
  servi: (depuisLaCopie) => {
    if (get().horsLigne !== depuisLaCopie) set({ horsLigne: depuisLaCopie });
  },
  definirCopie: (copie) => set({ copie }),
  definirEnCours: (enCours) => set({ enCours }),
}));
