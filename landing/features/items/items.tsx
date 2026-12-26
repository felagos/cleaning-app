import type { Translations } from "@/core/language";
import { Icon, type IconName } from "@/shared/icon/icon";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./items.module.css";

const texts: Translations<typeof es> = { es, en };

/** What some items do and what is lost without them, in the words of the application. */
export function Items({ page }: SectionProps) {
  const t = texts[page.language];
  const { items: explained } = page.application;
  const items: { icon: IconName; name: string; what: string; lose: string }[] = [
    { icon: "ai", ...explained.copilot },
    { icon: "recall", ...explained.recall },
    { icon: "web-search", ...explained.webSearch },
    { icon: "voice", ...explained.onlineVoice },
    { icon: "maps", ...explained.offlineMaps },
  ];
  return (
    <section>
      <div className={styles.heading}>
        <h2 id="items-title">{t.title}</h2>
        <p>{t.text}</p>
      </div>
      <table className={styles.table} aria-labelledby="items-title">
        <thead>
          <tr>
            <th scope="col">{t.name}</th>
            <th scope="col">{t.what}</th>
            <th scope="col">{t.lose}</th>
          </tr>
        </thead>
        <tbody>
          {items.map((item) => (
            <tr key={item.icon}>
              <th scope="row">
                <Icon name={item.icon} />
                <span>{item.name}</span>
              </th>
              <td>
                <b>{t.what}</b>
                {item.what}
              </td>
              <td>
                <b>{t.lose}</b>
                {item.lose}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
