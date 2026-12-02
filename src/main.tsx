import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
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

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
