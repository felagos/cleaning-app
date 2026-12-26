import { notFound } from "next/navigation";
import { Footer, Header, pageIn, SECTIONS } from "@/composition";
import { isLanguage } from "@/core/language";
import styles from "./page.module.css";

export default async function Page({ params }: PageProps<"/[lang]">) {
  const { lang } = await params;
  if (!isLanguage(lang)) notFound();
  const page = await pageIn(lang);
  return (
    <>
      <Header page={page} />
      <main id="content" className={styles.page}>
        {SECTIONS.map((Section, i) => (
          <Section key={i} page={page} />
        ))}
      </main>
      <Footer page={page} />
    </>
  );
}
