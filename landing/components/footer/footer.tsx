import { Brand } from "@/components/brand/brand";
import { type Language, otherThan } from "@/lib/languages";
import { LICENSE, REPOSITORY, VERSION } from "@/lib/links";
import { textsOf } from "@/lib/texts";
import styles from "./footer.module.css";

export function Footer({ language }: { language: Language }) {
  const { t } = textsOf(language);
  const other = otherThan(language);
  return (
    <footer className={styles.footer}>
      <Brand language={language} size={30} />
      <ul className={styles.links}>
        <li>
          <a href={REPOSITORY}>{t.footer.code}</a>
        </li>
        <li>
          <a href={LICENSE}>{t.footer.license}</a>
        </li>
        <li>
          <a href={`/${other}`} lang={other} hrefLang={other}>
            {t.nav.other}
          </a>
        </li>
        <li>
          <a href="#top">{t.footer.top}</a>
        </li>
      </ul>
      <p>
        {t.footer.author} {VERSION}. {t.footer.trademark}
      </p>
    </footer>
  );
}
