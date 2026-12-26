import type { Translations } from "@/core/language";
import { Button } from "@/shared/button/button";
import { CopyLink } from "@/shared/copy-link/copy-link";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./download.module.css";

const texts: Translations<typeof es> = { es, en };

type Props = SectionProps & { wide?: boolean };

/** The installer is of no use on a phone: there, it offers copying the address of the page. */
export function Download({ page, wide = false }: Props) {
  const t = texts[page.language];
  if (page.onPhone) {
    return (
      <CopyLink
        label={t.copy}
        note={t.copyNote}
        copied={t.copied}
        failed={t.notCopied}
        wide={wide}
      />
    );
  }
  return (
    <div>
      <Button href={page.release.download} wide={wide}>
        {t.button}
      </Button>
      <p className={styles.needs}>{t.needs}</p>
    </div>
  );
}
