import { Capture } from "@/components/capture/capture";
import type { Language } from "@/lib/languages";
import { REPOSITORY } from "@/lib/links";
import { textsOf } from "@/lib/texts";
import styles from "./advanced.module.css";

export function Advanced({ language }: { language: Language }) {
  const { t } = textsOf(language);
  return (
    <section className={styles.advanced}>
      <div className={styles.words}>
        <h2>{t.advanced.title}</h2>
        <p>{t.advanced.text}</p>
        <dl>
          <div>
            <dt>{t.advanced.offlineTitle}</dt>
            <dd>{t.advanced.offline}</dd>
          </div>
          <div>
            <dt>{t.advanced.openTitle}</dt>
            <dd>
              {t.advanced.open} <a href={REPOSITORY}>{t.advanced.code}</a>
            </dd>
          </div>
        </dl>
      </div>
      <div className={styles.side}>
        <div className={styles.window}>
          <Capture name="adv" language={language} alt={t.advanced.capture} />
        </div>
      </div>
    </section>
  );
}
