"use client";

import { type ReactNode, useState } from "react";
import styles from "./steps.module.css";

type Step = { id: string; title: string; detail: string; capture: ReactNode };

/** Each step shows its capture. */
export function Steps({ title, steps }: { title: string; steps: Step[] }) {
  const [current, setCurrent] = useState(0);
  return (
    <section className={styles.steps} id="steps">
      <div className={styles.words}>
        <h2>{title}</h2>
        <ol className={styles.list}>
          {steps.map((step, i) => (
            <li key={step.id}>
              <button type="button" className={styles.step} aria-pressed={i === current} onClick={() => setCurrent(i)}>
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
              className={i === current ? `${styles.shot} ${styles.current}` : styles.shot}
              data-shot={step.id}
            >
              <div className={styles.window}>{step.capture}</div>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}
