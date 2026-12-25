import { headers } from "next/headers";
import { notFound } from "next/navigation";
import { Advanced } from "@/components/advanced/advanced";
import { Capture } from "@/components/capture/capture";
import { Close } from "@/components/close/close";
import { Footer } from "@/components/footer/footer";
import { Functions } from "@/components/functions/functions";
import { Header } from "@/components/header/header";
import { Hero } from "@/components/hero/hero";
import { Items } from "@/components/items/items";
import { Questions } from "@/components/questions/questions";
import { Steps } from "@/components/steps/steps";
import { Undo } from "@/components/undo/undo";
import { isLanguage } from "@/lib/languages";
import { textsOf } from "@/lib/texts";
import styles from "./page.module.css";

export default async function Page({ params }: PageProps<"/[lang]">) {
  const { lang } = await params;
  if (!isLanguage(lang)) notFound();
  const { t } = textsOf(lang);
  const onPhone = /Android|iPhone|iPad|iPod|Mobile/i.test((await headers()).get("user-agent") ?? "");

  // The steps run in the browser: they only receive their own texts.
  const steps = [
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
  ];

  return (
    <>
      <Header language={lang} />
      <main id="content" className={styles.page}>
        <Hero language={lang} onPhone={onPhone} />
        <Functions language={lang} />
        <Steps title={t.steps.title} steps={steps} />
        <Items language={lang} />
        <Undo language={lang} />
        <Advanced language={lang} />
        <Questions language={lang} />
        <Close language={lang} onPhone={onPhone} />
      </main>
      <Footer language={lang} />
    </>
  );
}
