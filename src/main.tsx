import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { aplicarTemaGuardado } from "./lib/tema";
import "./styles.css";

// Aplica o tema guardado em localStorage antes do primeiro render,
// para não haver um flash do tema claro quando outro está guardado.
aplicarTemaGuardado();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
