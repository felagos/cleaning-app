import type { ReactNode } from "react";
import type { Translations } from "@/core/language";
import type { SectionProps } from "@/shared/section";
import en from "./en.json";
import es from "./es.json";
import styles from "./questions.module.css";

const texts: Translations<typeof es> = { es, en };

export function Questions({ page }: SectionProps) {
  const t = texts[page.language];
  const questions: [string, ReactNode][] = [
    [t.fast, t.fastAnswer],
    [t.safe, t.safeAnswer],
    [
      t.warning,
      <>
        {t.warningAnswer} <a href={page.release.page}>{t.warningLink}</a>
      </>,
    ],
    [t.internet, t.internetAnswer],
    [t.permission, t.permissionAnswer],
    [t.update, t.updateAnswer],
    [t.newVersion, t.newVersionAnswer],
    [t.passwords, t.passwordsAnswer],
    [t.recover, t.recoverAnswer],
    [t.uninstall, t.uninstallAnswer],
  ];
  return (
    <section className={styles.questions} id="questions">
      <h2>{t.title}</h2>
      <div>
        {questions.map(([question, answer]) => (
          <details key={question} className={styles.question}>
            <summary>
              {question}
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M5 9l7 7 7-7" />
              </svg>
            </summary>
            <p>{answer}</p>
          </details>
        ))}
      </div>
    </section>
  );
}
