import type { Translations } from "@/core/language";
import { Brand } from "@/shared/brand/brand";
import { LanguageSwitch } from "@/shared/language-switch/language-switch";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./footer.module.css";

const texts: Translations<typeof es> = { es, en };

export function Footer({ page }: SectionProps) {
  const t = texts[page.language];
  return (
    <footer className={styles.footer}>
      <Brand name={page.application.name} size={30} />
      <ul className={styles.links}>
        <li>
          <a href={page.release.repository}>{t.code}</a>
        </li>
        <li>
          <a href={page.release.license}>{t.license}</a>
        </li>
        <li>
          <a href={page.release.issues}>{t.help}</a>
        </li>
        <li>
          <LanguageSwitch language={page.language} />
        </li>
      </ul>
      <p>
        {t.author} {page.release.version}. {t.trademark}
      </p>
      <div className={styles.track}>
        <a className={styles.top} href="#top" aria-label={t.top} title={t.top}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M12 20V5M5 11.5 12 4.5l7 7" />
          </svg>
        </a>
      </div>
    </footer>
  );
}
