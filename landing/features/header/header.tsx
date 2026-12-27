import type { Translations } from "@/core/language";
import { Brand } from "@/shared/brand/brand";
import { ByDevice } from "@/shared/by-device";
import { Button } from "@/shared/button/button";
import { LanguageSwitch } from "@/shared/language-switch/language-switch";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./header.module.css";

const texts: Translations<typeof es> = { es, en };

export function Header({ page }: SectionProps) {
  const t = texts[page.language];
  const download = (href: string) => (
    <Button href={href} small>
      {t.download}
    </Button>
  );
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
        <div className={styles.language}>
          <LanguageSwitch language={page.language} short />
        </div>
        <span className={styles.download}>
          {page.onPhone ? (
            download("#download")
          ) : (
            <ByDevice pc={download(page.release.download)} phone={download("#download")} />
          )}
        </span>
      </header>
    </>
  );
}
