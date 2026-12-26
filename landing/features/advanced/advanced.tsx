import type { Translations } from "@/core/language";
import { Capture } from "@/shared/capture/capture";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./advanced.module.css";

const texts: Translations<typeof es> = { es, en };

export function Advanced({ page }: SectionProps) {
  const t = texts[page.language];
  return (
    <section className={styles.advanced}>
      <div className={styles.words}>
        <h2>{t.title}</h2>
        <p>{t.text}</p>
        <dl>
          <div>
            <dt>{t.offlineTitle}</dt>
            <dd>{t.offline}</dd>
          </div>
          <div>
            <dt>{t.openTitle}</dt>
            <dd>
              {t.open} <a href={page.release.repository}>{t.code}</a>
            </dd>
          </div>
        </dl>
      </div>
      <div className={styles.side}>
        <div className={styles.window}>
          <Capture name="adv" language={page.language} alt={t.capture} />
        </div>
      </div>
    </section>
  );
}
