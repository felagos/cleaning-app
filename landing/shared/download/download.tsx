import type { Translations } from "@/core/language";
import { ByDevice } from "@/shared/by-device";
import { Button } from "@/shared/button/button";
import type { SectionProps } from "@/shared/section";
import { SendLink } from "@/shared/send-link/send-link";
import en from "./en.json";
import es from "./es.json";
import styles from "./download.module.css";

const texts: Translations<typeof es> = { es, en };

type Props = SectionProps & { wide?: boolean };

/** The installer is of no use on a phone: there, it offers sending the address of the page to the PC first. The link to the
 *  installer stays because search engines read the page as a phone does. */
export function Download({ page, wide = false }: Props) {
  const t = texts[page.language];
  const phone = (
    <div>
      <SendLink label={t.send} note={t.sendNote} copied={t.copied} failed={t.notCopied} wide={wide} />
      <p className={styles.installer}>
        {t.free} <a href={page.release.download}>{t.installer}</a>
      </p>
    </div>
  );
  const pc = (
    <div>
      <Button href={page.release.download} wide={wide}>
        {t.button}
      </Button>
      <p className={styles.needs}>{t.needs}</p>
    </div>
  );
  return page.onPhone ? phone : <ByDevice pc={pc} phone={phone} />;
}
