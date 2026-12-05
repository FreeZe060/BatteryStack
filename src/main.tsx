import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import Summary from "./Summary";
import { LanguageProvider } from "./i18n";
import "./styles.css";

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

// La même page sert deux fenêtres : les réglages, et le résumé ouvert par
// le raccourci clavier (label « summary », voir src-tauri/src/summary.rs).
const isSummary = getCurrentWindow().label === "summary";
document.documentElement.classList.toggle("summary-window", isSummary);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <LanguageProvider>{isSummary ? <Summary /> : <App />}</LanguageProvider>
  </StrictMode>,
);
