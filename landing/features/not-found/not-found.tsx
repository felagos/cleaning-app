import { LANGUAGES, type Translations } from "@/core/language";
import { Button } from "@/shared/button/button";
import en from "./en.json";
import es from "./es.json";
import styles from "./not-found.module.css";

const texts: Translations<typeof es> = { es, en };

/** The address does not say in which language to answer, so it answers in all of them. */
export function NotFound() {
  return (
    <main className={styles.panel}>
      {LANGUAGES.map((language) => {
        const t = texts[language];
        return (
          <section key={language} lang={language}>
            <h1>{t.title}</h1>
            <p>{t.text}</p>
            <Button href={`/${language}`}>{t.home}</Button>
          </section>
        );
      })}
    </main>
  );
}
