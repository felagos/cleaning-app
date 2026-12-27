import Link from "next/link";
import { type Language, LANGUAGE_NAMES, LANGUAGES, type Translations } from "@/core/language";
import en from "./en.json";
import es from "./es.json";
import styles from "./language-switch.module.css";

const texts: Translations<typeof es> = { es, en };

type Props = {
  language: Language;
  /** On phones, it shows the code of each language instead of its name. */
  short?: boolean;
};

/** All the languages, always in the same order: one alone would look like the current one when it is the other. */
export function LanguageSwitch({ language: current, short = false }: Props) {
  const t = texts[current];
  return (
    <div className={short ? `${styles.languages} ${styles.short}` : styles.languages} role="group" aria-label={t.label}>
      {LANGUAGES.map((language) => {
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
          <span key={language} className={styles.current} aria-current="true">
            {name}
          </span>
        ) : (
          // Without loading the page again, and staying at the same height. Few change it: it is not worth fetching before.
          <Link
            key={language}
            href={`/${language}`}
            lang={language}
            hrefLang={language}
            scroll={false}
            prefetch={false}
          >
            {name}
          </Link>
        );
      })}
    </div>
  );
}
