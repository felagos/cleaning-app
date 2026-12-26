import { LANGUAGE_NAMES, otherThan, type Translations } from "@/core/language";
import { Brand } from "@/shared/brand/brand";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./footer.module.css";

const texts: Translations<typeof es> = { es, en };

export function Footer({ page }: SectionProps) {
  const t = texts[page.language];
  const other = otherThan(page.language);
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
          <a href={`/${other}`} lang={other} hrefLang={other}>
            {LANGUAGE_NAMES[other]}
          </a>
        </li>
        <li>
          <a href="#top">{t.top}</a>
        </li>
      </ul>
      <p>
        {t.author} {page.release.version}. {t.trademark}
      </p>
    </footer>
  );
}
