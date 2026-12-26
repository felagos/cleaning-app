"use client";

import { type CSSProperties, useRef, useState } from "react";
import styles from "./history-demo.module.css";

type Props = {
  title: string;
  items: string[];
  words: { disabled: string; undone: string; undo: string; undoAll: string; redo: string; allUndone: string };
};

/** Between one row and the next, when all are undone together. */
const STAGGER = 60;

/** Demo of the history of the application. It changes nothing. */
export function HistoryDemo({ title, items, words }: Props) {
  // Each item undone, with the delay of its confirmation in milliseconds.
  const [undone, setUndone] = useState<ReadonlyMap<string, number>>(new Map());
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const all = useRef<HTMLButtonElement>(null);
  const done = undone.size === items.length;

  function undo(item: string) {
    // A disabled button loses the focus: it goes to the next one that works.
    const next = items.find((other) => other !== item && !undone.has(other));
    (next === undefined ? all.current : buttons.current.get(next))?.focus();
    setUndone(new Map([...undone, [item, 0]]));
  }

  function undoAll() {
    const left = items.filter((item) => !undone.has(item));
    setUndone(new Map([...undone, ...left.map((item, i) => [item, i * STAGGER] as const)]));
  }

  return (
    <div className={styles.history}>
      <p className={styles.title}>{title}</p>
      <ul>
        {items.map((item) => (
          <li
            key={item}
            className={undone.has(item) ? `${styles.row} ${styles.undone}` : styles.row}
            style={{ "--delay": `${undone.get(item) ?? 0}ms` } as CSSProperties}
          >
            <span>
              <strong>{item}</strong>
              <span className={styles.state}>{undone.has(item) ? words.undone : words.disabled}</span>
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
      <div className={styles.all}>
        <button type="button" className={styles.undoAll} ref={all} onClick={done ? () => setUndone(new Map()) : undoAll}>
          {done ? words.redo : words.undoAll}
        </button>
        <p role="status">{done ? words.allUndone : ""}</p>
      </div>
    </div>
  );
}
