"use client";

import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import styles from "./steps-viewer.module.css";

type Step = { id: string; title: string; detail: string; capture: ReactNode };

/** The card and the captures move together. The curve is `--slide`, that of the styles. */
const SLIDE = { duration: 500, easing: "cubic-bezier(0.32, 0.72, 0, 1)" };

/** Each step shows its capture. */
export function StepsViewer({ title, steps }: { title: string; steps: Step[] }) {
  const [current, setCurrent] = useState(0);
  const card = useRef<HTMLSpanElement>(null);
  const before = useRef<DOMRect>(undefined);

  function choose(step: number) {
    if (step === current) return;
    // Where it is seen now, even if it was still moving.
    before.current = card.current?.getBoundingClientRect();
    setCurrent(step);
  }

  // The card is already in its new step: it is moved back to where it was, and slides from there.
  useLayoutEffect(() => {
    const from = before.current;
    if (!card.current || !from || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const to = card.current.getBoundingClientRect();
    const start = `translateY(${from.top - to.top}px) scaleY(${from.height / to.height})`;
    card.current.animate([{ transform: start }, { transform: "none" }], SLIDE);
  }, [current]);

  return (
    <>
      <div className={styles.words}>
        <h2>{title}</h2>
        <ol className={styles.list}>
          {steps.map((step, i) => (
            <li key={step.id}>
              {i === current && <span ref={card} className={styles.card} />}
              <button type="button" className={styles.step} aria-pressed={i === current} onClick={() => choose(i)}>
                <span className={styles.number}>{i + 1}</span>
                <span>
                  <strong>{step.title}</strong>
                  <span className={styles.detail}>{step.detail}</span>
                </span>
              </button>
            </li>
          ))}
        </ol>
      </div>
      <div className={styles.side} aria-live="polite">
        <div className={styles.frame}>
          {steps.map((step, i) => (
            <div
              key={step.id}
              className={[styles.shot, i === current && styles.current, i > current && styles.raised]
                .filter(Boolean)
                .join(" ")}
              data-shot={step.id}
            >
              <div className={styles.window}>{step.capture}</div>
            </div>
          ))}
        </div>
      </div>
    </>
  );
}
