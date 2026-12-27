import type { Translations } from "@/core/language";
import { Capture } from "@/shared/capture/capture";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./programs.module.css";

const texts: Translations<typeof es> = { es, en };

export function Programs({ page }: SectionProps) {
  const t = texts[page.language];
  return (
    <section className={styles.programs}>
      <div className={styles.words}>
        <h2>{t.title}</h2>
        <div>
          <p>{t.text}</p>
          <p className={styles.note}>{t.note}</p>
        </div>
      </div>
      <div className={styles.window}>
        <Capture name="prog" language={page.language} alt={t.capture} />
      </div>
    </section>
  );
}
