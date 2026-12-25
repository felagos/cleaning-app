import type { Language } from "@/lib/languages";
import { textsOf } from "@/lib/texts";
import styles from "./brand.module.css";

export function Brand({ language, size }: { language: Language; size: number }) {
  return (
    <a className={styles.brand} href="#top">
      <img src="/icon.svg" width={size} height={size} alt="" />
      {textsOf(language).app.app.name}
    </a>
  );
}
