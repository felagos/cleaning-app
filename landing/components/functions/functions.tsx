import { Icon, type IconName } from "@/components/icon/icon";
import type { Language } from "@/lib/languages";
import { textsOf } from "@/lib/texts";
import styles from "./functions.module.css";

export function Functions({ language }: { language: Language }) {
  const { t, app } = textsOf(language);
  const functions: { icon: IconName; title: string; text: string }[] = [
    { icon: "services", title: t.functions.servicesTitle, text: t.functions.services },
    { icon: "telemetry", title: app.categories.telemetry.title, text: t.functions.telemetry },
    { icon: "ai", title: app.categories.ai.title, text: t.functions.ai },
    { icon: "files", title: t.functions.filesTitle, text: t.functions.files },
  ];
  return (
    <section className={styles.functions} id="functions">
      <h2>{t.functions.title}</h2>
      <ul className={styles.list}>
        {functions.map((f) => (
          <li key={f.icon}>
            <Icon name={f.icon} />
            <h3>{f.title}</h3>
            <p>{f.text}</p>
          </li>
        ))}
      </ul>
    </section>
  );
}
