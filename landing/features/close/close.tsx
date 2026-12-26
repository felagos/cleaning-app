import type { Translations } from "@/core/language";
import { Download } from "@/shared/download/download";
import { Icon } from "@/shared/icon/icon";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./close.module.css";

const texts: Translations<typeof es> = { es, en };

export function Close({ page }: SectionProps) {
  return (
    <section className={styles.close} id="download">
      <div className={styles.left} aria-hidden="true">
        <Icon name="telemetry" />
        <Icon name="ai" />
      </div>
      <div>
        <h2>{texts[page.language].title}</h2>
        <div className={styles.download}>
          <Download page={page} />
        </div>
      </div>
      <div className={styles.right} aria-hidden="true">
        <Icon name="recall" />
        <Icon name="maps" />
      </div>
    </section>
  );
}
