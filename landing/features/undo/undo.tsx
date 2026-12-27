import type { Translations } from "@/core/language";
import { Download } from "@/shared/download/download";
import { Icon } from "@/shared/icon/icon";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import { HistoryDemo } from "./history-demo/history-demo";
import styles from "./undo.module.css";

const texts: Translations<typeof es> = { es, en };

export function Undo({ page }: SectionProps) {
  const t = texts[page.language];
  const { history, items } = page.application;
  return (
    <section className={styles.undo}>
      <div className={styles.demo}>
        <HistoryDemo
          title={history.title}
          items={[items.copilot.name, items.webSearch.name, items.offlineMaps.name]}
          words={{
            disabled: history.disabled,
            undone: history.undone,
            undo: history.undo,
            undoAll: history.undoAll,
            redo: t.redo,
            allUndone: t.allUndone,
          }}
        />
        <p className={styles.note}>{t.demo}</p>
      </div>
      <div className={styles.words}>
        <h2>{t.title}</h2>
        <p>{t.text}</p>
        <p className={styles.warning}>
          <Icon name="files" />
          <span>{t.files}</span>
        </p>
        <div className={styles.download}>
          <Download page={page} wide />
        </div>
      </div>
    </section>
  );
}
