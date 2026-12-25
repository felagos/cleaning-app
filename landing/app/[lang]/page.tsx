import { headers } from "next/headers";
import { notFound } from "next/navigation";
import { Capture } from "@/components/capture";
import { CopyLink } from "@/components/copy-link";
import { HistoryDemo } from "@/components/history-demo";
import { Icon, type IconName } from "@/components/icons";
import { Steps } from "@/components/steps";
import { isLanguage } from "@/lib/languages";
import { DOWNLOAD, LICENSE, REPOSITORY, VERSION } from "@/lib/links";
import { textsOf } from "@/lib/texts";

export default async function Page({ params }: PageProps<"/[lang]">) {
  const { lang } = await params;
  if (!isLanguage(lang)) notFound();
  const { t, app } = textsOf(lang);
  const other = lang === "es" ? "en" : "es";
  const onPhone = /Android|iPhone|iPad|iPod|Mobile/i.test((await headers()).get("user-agent") ?? "");

  const download = onPhone ? (
    <CopyLink
      label={t.download.copy}
      note={t.download.copyNote}
      copied={t.download.copied}
      failed={t.download.notCopied}
    />
  ) : (
    <div className="download">
      <a className="button" href={DOWNLOAD}>
        {t.download.button}
      </a>
      <p className="needs">{t.download.needs}</p>
    </div>
  );

  const brand = (size: number) => (
    <a className="brand" href="#top">
      <img src="/icon.svg" width={size} height={size} alt="" />
      {app.app.name}
    </a>
  );

  const functions: { icon: IconName; title: string; text: string }[] = [
    { icon: "services", title: t.functions.servicesTitle, text: t.functions.services },
    { icon: "telemetry", title: app.categories.telemetry.title, text: t.functions.telemetry },
    { icon: "ai", title: app.categories.ai.title, text: t.functions.ai },
    { icon: "files", title: t.functions.filesTitle, text: t.functions.files },
  ];

  const items: { icon: IconName; name: string; what: string; lose: string }[] = [
    { icon: "ai", ...app.catalog.copilot },
    { icon: "recall", ...app.catalog.recall },
    { icon: "web-search", ...app.catalog["busqueda-web"] },
    { icon: "voice", ...app.catalog["voz-en-linea"] },
    { icon: "maps", ...app.catalog.MapsBroker },
  ];

  const questions = [
    [t.questions.fast, t.questions.fastAnswer],
    [t.questions.safe, t.questions.safeAnswer],
    [t.questions.permission, t.questions.permissionAnswer],
    [t.questions.update, t.questions.updateAnswer],
    [t.questions.passwords, t.questions.passwordsAnswer],
    [t.questions.uninstall, t.questions.uninstallAnswer],
  ];

  return (
    <>
      <a className="skip" href="#content">
        {t.nav.skip}
      </a>
      <header className="top">
        {brand(36)}
        <nav aria-label={t.nav.label}>
          <a href="#functions">{t.nav.functions}</a>
          <a href="#steps">{t.nav.steps}</a>
          <a href="#questions">{t.nav.questions}</a>
        </nav>
        <a className="language" href={`/${other}`} lang={other} hrefLang={other}>
          {t.nav.other}
        </a>
        <a className="button small" href="#download">
          {t.nav.download}
        </a>
      </header>

      <main id="content">
        <section className="hero panel">
          <div className="words">
            <h1>
              {t.hero.titleStart} <span>{t.hero.titleEnd}</span>
            </h1>
            <p className="lead">{t.hero.text}</p>
            {download}
          </div>
          <div className="window">
            <Capture name="ia" language={lang} alt={t.hero.capture} first />
          </div>
        </section>

        <section className="functions" id="functions">
          <h2>{t.functions.title}</h2>
          <ul>
            {functions.map((f) => (
              <li key={f.icon}>
                <Icon name={f.icon} />
                <h3>{f.title}</h3>
                <p>{f.text}</p>
              </li>
            ))}
          </ul>
        </section>

        <Steps
          title={t.steps.title}
          steps={[
            {
              id: "choose",
              title: t.steps.chooseTitle,
              detail: t.steps.choose,
              capture: <Capture name="sel" language={lang} alt={t.steps.chooseCapture} />,
            },
            {
              id: "read",
              title: t.steps.readTitle,
              detail: t.steps.read,
              capture: <Capture name="det" language={lang} alt={t.steps.readCapture} />,
            },
            {
              id: "review",
              title: t.steps.reviewTitle,
              detail: t.steps.review,
              capture: <Capture name="rev" language={lang} alt={t.steps.reviewCapture} />,
            },
          ]}
        />

        <section className="items">
          <div className="heading">
            <h2 id="items-title">{t.items.title}</h2>
            <p>{t.items.text}</p>
          </div>
          <table aria-labelledby="items-title">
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

        <section className="undo">
          <div className="demo">
            <HistoryDemo
              title={app.history.title}
              items={[app.catalog.copilot.name, app.catalog["busqueda-web"].name, app.catalog.MapsBroker.name]}
              words={{
                disabled: app.history.disabled,
                undone: app.history.undone,
                undo: app.history.undo,
                undoAll: app.history.undoAll,
                redo: t.undo.redo,
                allUndone: t.undo.allUndone,
              }}
            />
            <p className="note">{t.undo.demo}</p>
          </div>
          <div className="words">
            <h2>{t.undo.title}</h2>
            <p>{t.undo.text}</p>
            <p className="warning">
              <Icon name="files" />
              <span>{t.undo.files}</span>
            </p>
          </div>
        </section>

        <section className="advanced panel">
          <div className="words">
            <h2>{t.advanced.title}</h2>
            <p>{t.advanced.text}</p>
            <dl>
              <div>
                <dt>{t.advanced.offlineTitle}</dt>
                <dd>{t.advanced.offline}</dd>
              </div>
              <div>
                <dt>{t.advanced.openTitle}</dt>
                <dd>
                  {t.advanced.open} <a href={REPOSITORY}>{t.advanced.code}</a>
                </dd>
              </div>
            </dl>
          </div>
          <div className="window">
            <Capture name="adv" language={lang} alt={t.advanced.capture} />
          </div>
        </section>

        <section className="questions" id="questions">
          <h2>{t.questions.title}</h2>
          <div>
            {questions.map(([question, answer]) => (
              <details key={question}>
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

        <section className="close panel" id="download">
          <div className="left" aria-hidden="true">
            <Icon name="telemetry" />
            <Icon name="ai" />
          </div>
          <div className="words">
            <h2>{t.close.title}</h2>
            {download}
          </div>
          <div className="right" aria-hidden="true">
            <Icon name="recall" />
            <Icon name="maps" />
          </div>
        </section>
      </main>

      <footer>
        {brand(30)}
        <ul>
          <li>
            <a href={REPOSITORY}>{t.footer.code}</a>
          </li>
          <li>
            <a href={LICENSE}>{t.footer.license}</a>
          </li>
          <li>
            <a href={`/${other}`} lang={other} hrefLang={other}>
              {t.nav.other}
            </a>
          </li>
          <li>
            <a href="#top">{t.footer.top}</a>
          </li>
        </ul>
        <p>
          {t.footer.author} {VERSION}. {t.footer.trademark}
        </p>
      </footer>
    </>
  );
}
