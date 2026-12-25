import { Brand } from "@/components/brand/brand";
import { Button } from "@/components/button/button";
import { type Language, otherThan } from "@/lib/languages";
import { textsOf } from "@/lib/texts";
import styles from "./header.module.css";

export function Header({ language }: { language: Language }) {
  const { t } = textsOf(language);
  const other = otherThan(language);
  return (
    <>
      <a className={styles.skip} href="#content">
        {t.nav.skip}
      </a>
      <header className={styles.header}>
        <Brand language={language} size={36} />
        <nav className={styles.sections} aria-label={t.nav.label}>
          <a href="#functions">{t.nav.functions}</a>
          <a href="#steps">{t.nav.steps}</a>
          <a href="#questions">{t.nav.questions}</a>
        </nav>
        <a className={styles.language} href={`/${other}`} lang={other} hrefLang={other}>
          {t.nav.other}
        </a>
        <span className={styles.download}>
          <Button href="#download" small>
            {t.nav.download}
          </Button>
        </span>
      </header>
    </>
  );
}
