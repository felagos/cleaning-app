"use client";

import Link from "next/link";
import { type CSSProperties, useEffect, useLayoutEffect, useRef, useState } from "react";
import { type Language, LANGUAGE_NAMES, LANGUAGES } from "@/core/language";
import styles from "./language-options.module.css";

const DURATION = 400;

/** The last movement of the card. It is outside of the component because changing the language replaces it: the new one
 *  continues the movement where the previous one left it. */
let last: { to: Language; from?: string; start: number } | undefined;

/** The same as `.card` in the styles. */
const placeOf = (language: Language) => `translateX(calc(${LANGUAGES.indexOf(language)} * (100% + var(--gap))))`;

function move(card: HTMLElement, to: Language) {
  if (last?.to !== to) {
    // If it is still moving, it turns around from where it is.
    const moving = card.getAnimations().length > 0;
    const from = last && (moving ? getComputedStyle(card).transform : placeOf(last.to));
    last = { to, from, start: performance.now() };
  }
  const elapsed = performance.now() - last.start;
  if (!last.from || elapsed >= DURATION) return;
  for (const previous of card.getAnimations()) previous.cancel();
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const animation = card.animate(still ? { opacity: [0, 1] } : { transform: [last.from, placeOf(to)] }, {
    duration: DURATION,
    easing: getComputedStyle(card).getPropertyValue("--slide"),
  });
  animation.currentTime = elapsed;
}

type Props = { language: Language; short: boolean };

export function LanguageOptions({ language: current, short }: Props) {
  // The card leaves when pressing, without waiting for the page in the other language.
  const [chosen, setChosen] = useState<Language>();
  const card = useRef<HTMLSpanElement>(null);
  const marked = chosen ?? current;

  useLayoutEffect(() => {
    if (card.current) move(card.current, marked);
  }, [marked]);
  useEffect(() => setChosen(undefined), [current]);

  const place = { "--count": LANGUAGES.length, "--place": LANGUAGES.indexOf(marked) } as CSSProperties;
  return (
    <div className={short ? `${styles.options} ${styles.short}` : styles.options} style={place}>
      <span ref={card} className={styles.card} />
      {LANGUAGES.map((language) => {
        const className = language === marked ? `${styles.option} ${styles.marked}` : styles.option;
        const name = (
          <>
            <span className={styles.name}>{LANGUAGE_NAMES[language]}</span>
            {short && (
              <span className={styles.code} aria-hidden="true">
                {language.toUpperCase()}
              </span>
            )}
          </>
        );
        return language === current ? (
          <span key={language} className={className} aria-current="true">
            {name}
          </span>
        ) : (
          // Without loading the page again, and staying at the same height. Few change it: it is not worth fetching before.
          <Link
            key={language}
            className={className}
            href={`/${language}`}
            lang={language}
            hrefLang={language}
            scroll={false}
            prefetch={false}
            onNavigate={() => setChosen(language)}
          >
            {name}
          </Link>
        );
      })}
    </div>
  );
}
