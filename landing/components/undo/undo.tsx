import { HistoryDemo } from "@/components/history-demo/history-demo";
import { Icon } from "@/components/icon/icon";
import type { Language } from "@/lib/languages";
import { textsOf } from "@/lib/texts";
import styles from "./undo.module.css";

export function Undo({ language }: { language: Language }) {
  const { t, app } = textsOf(language);
  return (
    <section className={styles.undo}>
      <div className={styles.demo}>
        <HistoryDemo
          title={app.history.title}
          items={[app.catalog.copilot.name, app.catalog["busqueda-web"].name, app.catalog.MapsBroker.name]}
          words={{
            disabled: app.history.disabled,
            undone: app.history.undone,
            undo: app.history.undo,
            undoAll: app.history.undoAll,
            redo: t.undo.redo,
            allUndone: t.undo.allUndone,
          }}
        />
        <p className={styles.note}>{t.undo.demo}</p>
      </div>
      <div className={styles.words}>
        <h2>{t.undo.title}</h2>
        <p>{t.undo.text}</p>
        <p className={styles.warning}>
          <Icon name="files" />
          <span>{t.undo.files}</span>
        </p>
      </div>
    </section>
  );
}
