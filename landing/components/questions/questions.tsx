import type { Language } from "@/lib/languages";
import { textsOf } from "@/lib/texts";
import styles from "./questions.module.css";

export function Questions({ language }: { language: Language }) {
  const { t } = textsOf(language);
  const questions = [
    [t.questions.fast, t.questions.fastAnswer],
    [t.questions.safe, t.questions.safeAnswer],
    [t.questions.permission, t.questions.permissionAnswer],
    [t.questions.update, t.questions.updateAnswer],
    [t.questions.passwords, t.questions.passwordsAnswer],
    [t.questions.uninstall, t.questions.uninstallAnswer],
  ];
  return (
    <section className={styles.questions} id="questions">
      <h2>{t.questions.title}</h2>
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
