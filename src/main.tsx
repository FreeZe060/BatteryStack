import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import Peek from "./Peek";
import Summary from "./Summary";
import { LanguageProvider } from "./i18n";
import "./styles.css";
import "./screens/screens.css";

// Sous Windows 11, Rust active le matériau Mica derrière la fenêtre et nous
// prévient avec cette variable (voir `src-tauri/src/window.rs`). Sans elle
// (Windows 10, ou `npm run dev` dans un navigateur), le CSS peint un fond opaque.
declare global {
  interface Window {
    __BATTERYSTACK_MICA__?: boolean;
  }
}
if (window.__BATTERYSTACK_MICA__) {
  document.documentElement.classList.add("mica");
}

// La même page sert trois fenêtres : les réglages, le résumé ouvert par le
// raccourci clavier (label « summary », voir src-tauri/src/summary.rs) et la
// pop-up de survol du widget (label « peek », voir src-tauri/src/peek.rs).
const label = getCurrentWindow().label;
const isSummary = label === "summary";
const isPeek = label === "peek";
document.documentElement.classList.toggle("summary-window", isSummary);
document.documentElement.classList.toggle("peek-window", isPeek);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <LanguageProvider>{isPeek ? <Peek /> : isSummary ? <Summary /> : <App />}</LanguageProvider>
  </StrictMode>,
);
