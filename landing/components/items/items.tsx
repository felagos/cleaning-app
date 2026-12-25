import { Icon, type IconName } from "@/components/icon/icon";
import type { Language } from "@/lib/languages";
import { textsOf } from "@/lib/texts";
import styles from "./items.module.css";

/** What some items do and what is lost without them, in the words of the application. */
export function Items({ language }: { language: Language }) {
  const { t, app } = textsOf(language);
  const items: { icon: IconName; name: string; what: string; lose: string }[] = [
    { icon: "ai", ...app.catalog.copilot },
    { icon: "recall", ...app.catalog.recall },
    { icon: "web-search", ...app.catalog["busqueda-web"] },
    { icon: "voice", ...app.catalog["voz-en-linea"] },
    { icon: "maps", ...app.catalog.MapsBroker },
  ];
  return (
    <section>
      <div className={styles.heading}>
        <h2 id="items-title">{t.items.title}</h2>
        <p>{t.items.text}</p>
      </div>
      <table className={styles.table} aria-labelledby="items-title">
        <thead>
          <tr>
            <th scope="col">{t.items.name}</th>
            <th scope="col">{t.items.what}</th>
            <th scope="col">{t.items.lose}</th>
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
                <b>{t.items.what}</b>
                {item.what}
              </td>
              <td>
                <b>{t.items.lose}</b>
                {item.lose}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
