import { type KeyboardEvent, useState } from "react";
import { Keycaps } from "../Summary";

/** Nom d'une touche au format attendu par Rust (« B », « 1 », « F9 »…). */
function keyName(e: KeyboardEvent): string | null {
  if (/^Key[A-Z]$/.test(e.code)) return e.code.slice(3);
  if (/^Digit[0-9]$/.test(e.code)) return e.code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(e.code)) return e.code;
  const named: Record<string, string> = {
    Space: "Space",
    Insert: "Insert",
    Home: "Home",
    End: "End",
    PageUp: "PageUp",
    PageDown: "PageDown",
    Pause: "Pause",
  };
  return named[e.code] ?? null;
}

/**
 * Champ qui enregistre un raccourci : on clique, on appuie sur la
 * combinaison voulue, c'est fait. Échap annule, Retour arrière désactive.
 */
export function ShortcutField(props: { value: string; onChange: (value: string) => void }) {
  const [recording, setRecording] = useState(false);

  const onKeyDown = (e: KeyboardEvent<HTMLButtonElement>) => {
    if (!recording) return;
    e.preventDefault();
    if (e.key === "Escape") return setRecording(false);
    if (e.key === "Backspace" || e.key === "Delete") {
      setRecording(false);
      return props.onChange("");
    }
    const key = keyName(e);
    const modifiers = [
      e.ctrlKey && "Ctrl",
      e.altKey && "Alt",
      e.shiftKey && "Shift",
      e.metaKey && "Super",
    ].filter(Boolean);
    // Il faut au moins une touche de modification, sinon le raccourci
    // volerait une touche normale à toutes les applis.
    if (!key || modifiers.length === 0) return;
    setRecording(false);
    props.onChange([...modifiers, key].join("+"));
  };

  return (
    <button
      type="button"
      className={`shortcut-field${recording ? " recording" : ""}`}
      onClick={() => setRecording(!recording)}
      onKeyDown={onKeyDown}
      onBlur={() => setRecording(false)}
      aria-label={
        recording
          ? "Appuie sur la combinaison voulue, Échap pour annuler"
          : `Raccourci actuel : ${props.value || "aucun"}. Activer pour le changer`
      }
    >
      {recording ? (
        <span>Appuie sur les touches…</span>
      ) : props.value ? (
        <Keycaps shortcut={props.value} />
      ) : (
        <span>Aucun</span>
      )}
    </button>
  );
}
