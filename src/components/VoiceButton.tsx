import { useEffect, useState } from "react";
import { announceBatteries, onVoiceSpeaking } from "../api";
import { useT } from "../i18n";

/**
 * Haut-parleur au trait ; pendant l'annonce, ses ondes s'allument l'une
 * après l'autre, comme le son qui sort (voir `.voice-button` dans styles.css).
 */
function SpeakerIcon() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
      <path d="M2.5 6v4h2.2L8 12.8V3.2L4.7 6z" />
      <path className="wave wave-1" d="M10.3 6.2a2.6 2.6 0 0 1 0 3.6" />
      <path className="wave wave-2" d="M12.1 4.4a5.2 5.2 0 0 1 0 7.2" />
    </svg>
  );
}

/**
 * Bouton « Écouter » : Windows lit les batteries à voix haute, comme avec
 * le raccourci. Pendant l'annonce, il devient « Arrêter ». L'état vient du
 * cœur Rust (événement `voice-speaking`), donc il suit aussi le raccourci
 * et le menu du tray.
 */
export function VoiceButton() {
  const t = useT();
  const [speaking, setSpeaking] = useState(false);

  useEffect(() => {
    const unlisten = onVoiceSpeaking(setSpeaking);
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  return (
    <button
      type="button"
      className={`button voice-button${speaking ? " speaking" : ""}`}
      onClick={() => announceBatteries()}
      aria-label={speaking ? t.voice.stopLabel : t.voice.listenLabel}
      aria-pressed={speaking}
    >
      <SpeakerIcon />
      <span>{speaking ? t.voice.stop : t.voice.listen}</span>
    </button>
  );
}
