import type { Translations } from "@/core/language";
import { Capture } from "@/shared/capture/capture";
import { Download } from "@/shared/download/download";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./hero.module.css";

const texts: Translations<typeof es> = { es, en };

export function Hero({ page }: SectionProps) {
  const t = texts[page.language];
  return (
    <section className={styles.hero}>
      <div className={styles.words}>
        <h1>
          {t.titleStart} <span>{t.titleEnd}</span>
        </h1>
        <p className={styles.lead}>{t.text}</p>
        <Download page={page} wide />
        <p className={styles.trust}>{t.trust}</p>
      </div>
      <div className={styles.side}>
        <div className={styles.window}>
          <Capture name="ia" language={page.language} alt={t.capture} first />
        </div>
      </div>
    </section>
  );
}
