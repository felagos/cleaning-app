import type { Translations } from "@/core/language";
import { Capture, type CaptureName } from "@/shared/capture/capture";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./steps.module.css";
import { StepsViewer } from "./steps-viewer/steps-viewer";

const texts: Translations<typeof es> = { es, en };

export function Steps({ page }: SectionProps) {
  const t = texts[page.language];
  const capture = (name: CaptureName, alt: string) => <Capture name={name} language={page.language} alt={alt} />;
  return (
    <section className={styles.steps} id="steps">
      <div className={styles.panel}>
        <StepsViewer
          title={t.title}
          steps={[
            { id: "choose", title: t.chooseTitle, detail: t.choose, capture: capture("sel", t.chooseCapture) },
            { id: "read", title: t.readTitle, detail: t.read, capture: capture("det", t.readCapture) },
            { id: "review", title: t.reviewTitle, detail: t.review, capture: capture("rev", t.reviewCapture) },
          ]}
        />
      </div>
    </section>
  );
}
