import { Download } from "@/components/download/download";
import { Icon } from "@/components/icon/icon";
import type { Language } from "@/lib/languages";
import { textsOf } from "@/lib/texts";
import styles from "./close.module.css";

export function Close({ language, onPhone }: { language: Language; onPhone: boolean }) {
  return (
    <section className={styles.close} id="download">
      <div className={styles.left} aria-hidden="true">
        <Icon name="telemetry" />
        <Icon name="ai" />
      </div>
      <div>
        <h2>{textsOf(language).t.close.title}</h2>
        <div className={styles.download}>
          <Download language={language} onPhone={onPhone} />
        </div>
      </div>
      <div className={styles.right} aria-hidden="true">
        <Icon name="recall" />
        <Icon name="maps" />
      </div>
    </section>
  );
}
