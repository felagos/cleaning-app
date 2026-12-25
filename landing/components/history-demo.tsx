"use client";

import { useRef, useState } from "react";

type Props = {
  title: string;
  items: string[];
  words: { disabled: string; undone: string; undo: string; undoAll: string; redo: string; allUndone: string };
};

/** Demo of the history of the application. It changes nothing. */
export function HistoryDemo({ title, items, words }: Props) {
  const [undone, setUndone] = useState<ReadonlySet<string>>(new Set());
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const all = useRef<HTMLButtonElement>(null);
  const done = undone.size === items.length;

  function undo(item: string) {
    // A disabled button loses the focus: it goes to the next one that works.
    const next = items.find((other) => other !== item && !undone.has(other));
    (next === undefined ? all.current : buttons.current.get(next))?.focus();
    setUndone(new Set([...undone, item]));
  }

  return (
    <div className="history">
      <h3>{title}</h3>
      <ul>
        {items.map((item) => (
          <li key={item} className={undone.has(item) ? "undone" : undefined}>
            <span>
              <strong>{item}</strong>
              <span className="state">{undone.has(item) ? words.undone : words.disabled}</span>
            </span>
            <button
              type="button"
              aria-label={`${words.undo}: ${item}`}
              disabled={undone.has(item)}
              onClick={() => undo(item)}
              ref={(button) => {
                if (button) buttons.current.set(item, button);
                else buttons.current.delete(item);
              }}
            >
              {words.undo}
            </button>
          </li>
        ))}
      </ul>
      <div className="all">
        <button type="button" className="undo-all" ref={all} onClick={() => setUndone(new Set(done ? [] : items))}>
          {done ? words.redo : words.undoAll}
        </button>
        <p role="status">{done ? words.allUndone : ""}</p>
      </div>
    </div>
  );
}
