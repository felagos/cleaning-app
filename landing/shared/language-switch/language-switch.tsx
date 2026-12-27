import type { Language, Translations } from "@/core/language";
import en from "./en.json";
import es from "./es.json";
import { LanguageOptions } from "./language-options/language-options";
import styles from "./language-switch.module.css";

const texts: Translations<typeof es> = { es, en };

type Props = {
  language: Language;
  /** On phones, it shows the code of each language instead of its name. */
  short?: boolean;
};

/** All the languages, always in the same order: one alone would look like the current one when it is the other. */
export function LanguageSwitch({ language, short = false }: Props) {
  const t = texts[language];
  return (
    <div className={styles.languages} role="group" aria-label={t.label}>
      <LanguageOptions language={language} short={short} />
    </div>
  );
}
