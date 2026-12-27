"use client";

import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { lowered, stepAt } from "./blind";
import styles from "./steps-viewer.module.css";

type Step = { id: string; title: string; detail: string; capture: ReactNode; close: ReactNode };

/** The card and the captures move together. The curve is `--slide`, that of the styles. */
const SLIDE = { duration: 500, easing: "cubic-bezier(0.32, 0.72, 0, 1)" };

/** Where the panel of the steps is, compared with its section. */
type Way = { start: number; length: number };

/** Each step shows its capture. On phones, all of them have theirs below, closer, and there is nothing to press. If the section is taller than its panel, the scroll goes through them too. */
export function StepsViewer({ title, steps }: { title: string; steps: Step[] }) {
  const [current, setCurrent] = useState(0);
  const card = useRef<HTMLSpanElement>(null);
  const before = useRef<DOMRect>(undefined);
  const words = useRef<HTMLDivElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const shown = useRef(0);
  const way = useRef<Way>({ start: 0, length: 0 });

  function show(step: number) {
    if (step === shown.current) return;
    // Where it is seen now, even if it was still moving.
    before.current = card.current?.getBoundingClientRect();
    shown.current = step;
    setCurrent(step);
  }

  function choose(step: number) {
    const section = words.current?.closest("section");
    const { start, length } = way.current;
    if (!section || !length) return show(step);
    // The scroll is what decides the step, so it is taken to the one that was pressed.
    const progress = step / (steps.length - 1);
    scrollBy({ top: section.getBoundingClientRect().top - start + progress * length });
  }

  useEffect(() => {
    const panel = words.current?.parentElement;
    const section = words.current?.closest("section");
    const box = frame.current;
    if (!panel || !section || !box) return;
    const shots = [...box.children] as HTMLElement[];

    function follow() {
      const { start, length } = way.current;
      if (!section || !length) return;
      const progress = (start - section.getBoundingClientRect().top) / length;
      const down = shots.map((_, i) => lowered(progress, i, shots.length));
      shots.forEach((shot, i) => {
        shot.style.setProperty("--down", `${down[i]}`);
        const covered = down[i + 1] === 1;
        shot.style.visibility = down[i] && !covered ? "visible" : "hidden";
      });
      show(stepAt(progress, shots.length));
    }

    // The styles decide if the panel stays, and here it is only measured.
    function measure() {
      if (!panel || !section || !box) return;
      const length = section.offsetHeight - panel.offsetHeight;
      way.current = length > 1 ? { start: parseFloat(getComputedStyle(panel).top), length } : { start: 0, length: 0 };
      box.toggleAttribute("data-follows", length > 1);
      // A screen reader announces the capture that was asked for, not all that the scroll goes past.
      box.ariaLive = length > 1 ? "off" : "polite";
      if (length > 1) return follow();
      for (const shot of shots) shot.removeAttribute("style");
    }

    const sizes = new ResizeObserver(measure);
    sizes.observe(section);
    sizes.observe(panel);
    addEventListener("scroll", follow, { passive: true });
    return () => {
      sizes.disconnect();
      removeEventListener("scroll", follow);
    };
  }, []);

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
      <div className={styles.words} ref={words}>
        <h2>{title}</h2>
        <ol className={styles.list}>
          {steps.map((step, i) => (
            <li key={step.id} className={i === current ? styles.chosen : undefined}>
              {i === current && <span ref={card} className={styles.card} />}
              <button
                type="button"
                className={styles.press}
                aria-labelledby={`step-${step.id}`}
                aria-pressed={i === current}
                onClick={() => choose(i)}
              />
              <div className={styles.step} id={`step-${step.id}`}>
                <span className={styles.number}>{i + 1}</span>
                <span>
                  <strong>{step.title}</strong>
                  <span className={styles.detail}>{step.detail}</span>
                </span>
              </div>
              <div className={styles.close}>{step.close}</div>
            </li>
          ))}
        </ol>
      </div>
      <div className={styles.side}>
        <div className={styles.frame} ref={frame} aria-live="polite">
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
