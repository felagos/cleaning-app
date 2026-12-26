import { LANGUAGE_NAMES, otherThan, type Translations } from "@/core/language";
import { Brand } from "@/shared/brand/brand";
import { Button } from "@/shared/button/button";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./header.module.css";

const texts: Translations<typeof es> = { es, en };

export function Header({ page }: SectionProps) {
  const t = texts[page.language];
  const other = otherThan(page.language);
  return (
    <>
      <a className={styles.skip} href="#content">
        {t.skip}
      </a>
      <header className={styles.header}>
        <Brand name={page.application.name} size={36} />
        <nav className={styles.sections} aria-label={t.label}>
          <a href="#functions">{t.functions}</a>
          <a href="#steps">{t.steps}</a>
          <a href="#questions">{t.questions}</a>
        </nav>
        <a className={styles.language} href={`/${other}`} lang={other} hrefLang={other}>
          {LANGUAGE_NAMES[other]}
        </a>
        <span className={styles.download}>
          <Button href="#download" small>
            {t.download}
          </Button>
        </span>
      </header>
    </>
  );
}
