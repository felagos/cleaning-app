import type { Translations } from "@/core/language";
import { Icon, type IconName } from "@/shared/icon/icon";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./functions.module.css";

const texts: Translations<typeof es> = { es, en };

export function Functions({ page }: SectionProps) {
  const t = texts[page.language];
  const functions: { icon: IconName; title: string; text: string }[] = [
    { icon: "services", title: t.servicesTitle, text: t.services },
    { icon: "telemetry", title: page.application.categories.telemetry, text: t.telemetry },
    { icon: "ai", title: page.application.categories.ai, text: t.ai },
    { icon: "files", title: t.filesTitle, text: t.files },
    { icon: "programs", title: page.application.programs, text: t.programs },
    { icon: "registry", title: page.application.registry, text: t.registry },
  ];
  return (
    <section className={styles.functions} id="functions">
      <h2>{t.title}</h2>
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
