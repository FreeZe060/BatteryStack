// Un nombre dont les chiffres roulent quand il change, comme un compteur :
// de 39 à 38, le « 3 » reste en place, le « 9 » descend et le « 8 » arrive
// d'en haut (l'inverse quand ça monte). Même mouvement que le widget de la
// barre des tâches. Coupé, comme toutes les animations, si Windows demande
// moins d'animations (règle `prefers-reduced-motion` de styles.css).

import { useEffect, useRef, useState } from "react";

interface Roll {
  from: number;
  to: number;
  /** Change à chaque roulement pour relancer l'animation CSS. */
  id: number;
}

/** Nombre de caractères identiques au début : seuls les suivants roulent. */
export function commonPrefix(a: string, b: string): number {
  if (a.length !== b.length) return 0;
  let i = 0;
  while (i < a.length && a[i] === b[i]) i++;
  return i;
}

export function RollingNumber({ value }: { value: number }) {
  const previous = useRef(value);
  const [roll, setRoll] = useState<Roll | null>(null);

  useEffect(() => {
    if (previous.current === value) return;
    const from = previous.current;
    previous.current = value;
    setRoll((r) => ({ from, to: value, id: (r?.id ?? 0) + 1 }));
  }, [value]);

  const text = String(value);
  if (!roll || roll.to !== value) return <>{text}</>;

  const old = String(roll.from);
  const keep = commonPrefix(old, text);
  const direction = value > roll.from ? "up" : "down";
  return (
    <>
      {text.slice(0, keep)}
      <span
        key={roll.id}
        className={`roll ${direction}`}
        aria-hidden="true"
        onAnimationEnd={(e) => {
          // Fin du nouveau chiffre : on revient au texte simple.
          if (e.target === e.currentTarget.lastChild) setRoll(null);
        }}
      >
        <span className="roll-old">{old.slice(keep)}</span>
        <span className="roll-new">{text.slice(keep)}</span>
      </span>
    </>
  );
}
