"use client";

import { type ReactNode, useState } from "react";

type Step = { id: string; title: string; detail: string; capture: ReactNode };

/** Each step shows its capture. */
export function Steps({ title, steps }: { title: string; steps: Step[] }) {
  const [current, setCurrent] = useState(0);
  return (
    <section className="steps panel" id="steps">
      <div className="words">
        <h2>{title}</h2>
        <ol>
          {steps.map((step, i) => (
            <li key={step.id}>
              <button type="button" aria-pressed={i === current} onClick={() => setCurrent(i)}>
                <span className="number">{i + 1}</span>
                <span>
                  <strong>{step.title}</strong>
                  <span className="detail">{step.detail}</span>
                </span>
              </button>
            </li>
          ))}
        </ol>
      </div>
      <div className="window" aria-live="polite">
        <div className="frame">
          {steps.map((step, i) => (
            <div key={step.id} className={i === current ? "shot current" : "shot"} data-shot={step.id}>
              {step.capture}
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}
