import { Button } from "@/components/button/button";
import { CopyLink } from "@/components/copy-link/copy-link";
import type { Language } from "@/lib/languages";
import { DOWNLOAD } from "@/lib/links";
import { textsOf } from "@/lib/texts";
import styles from "./download.module.css";

type Props = { language: Language; onPhone: boolean; wide?: boolean };

/** The installer is of no use on a phone: there, it offers copying the address of the page. */
export function Download({ language, onPhone, wide = false }: Props) {
  const { t } = textsOf(language);
  if (onPhone) {
    return (
      <CopyLink
        label={t.download.copy}
        note={t.download.copyNote}
        copied={t.download.copied}
        failed={t.download.notCopied}
        wide={wide}
      />
    );
  }
  return (
    <div>
      <Button href={DOWNLOAD} wide={wide}>
        {t.download.button}
      </Button>
      <p className={styles.needs}>{t.download.needs}</p>
    </div>
  );
}
