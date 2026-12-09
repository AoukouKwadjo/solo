import { Component, type ErrorInfo, type ReactNode } from "react";

import { TuileErreur } from "./TuileErreur";

interface Props {
  children: ReactNode;
}
interface State {
  erreur: Error | null;
}

/** Capture les erreurs de rendu d'une page (sinon React démonte tout → page
 *  blanche). Affiche un message lisible au lieu du vide, et logue le détail. */
export class ErrorBoundary extends Component<Props, State> {
  state: State = { erreur: null };

  static getDerivedStateFromError(erreur: Error): State {
    return { erreur };
  }

  componentDidCatch(erreur: Error, info: ErrorInfo) {
    console.error("Erreur de rendu de la page :", erreur, info.componentStack);
  }

  render() {
    const { erreur } = this.state;
    if (erreur) {
      return (
        <div className="h-full overflow-auto bg-bg p-6">
          <TuileErreur
            erreur={erreur}
            titre="Erreur d'affichage de cette page"
            onReessayer={() => this.setState({ erreur: null })}
          />
        </div>
      );
    }
    return this.props.children;
  }
}
