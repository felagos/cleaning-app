import { Capture } from "@/components/capture/capture";
import { Download } from "@/components/download/download";
import type { Language } from "@/lib/languages";
import { textsOf } from "@/lib/texts";
import styles from "./hero.module.css";

export function Hero({ language, onPhone }: { language: Language; onPhone: boolean }) {
  const { t } = textsOf(language);
  return (
    <section className={styles.hero}>
      <div className={styles.words}>
        <h1>
          {t.hero.titleStart} <span>{t.hero.titleEnd}</span>
        </h1>
        <p className={styles.lead}>{t.hero.text}</p>
        <Download language={language} onPhone={onPhone} wide />
      </div>
      <div className={styles.side}>
        <div className={styles.window}>
          <Capture name="ia" language={language} alt={t.hero.capture} first />
        </div>
      </div>
    </section>
  );
}
