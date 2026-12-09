import "./mode";
import "../lib/recharger-si-perime";

import React from "react";
import ReactDOM from "react-dom/client";

import "../index.css";
import { AppMobile } from "./AppMobile";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <AppMobile />
  </React.StrictMode>,
);
