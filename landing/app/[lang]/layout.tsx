import type { Metadata, Viewport } from "next";
import { notFound } from "next/navigation";
import { pageIn } from "@/composition";
import { isLanguage, LOCALES, otherThan, type Translations } from "@/core/language";
import { addressIn, TRANSLATED_ADDRESSES } from "@/core/site";
import { figtree } from "../fonts/figtree";
import en from "./en.json";
import es from "./es.json";
import "../globals.css";

const texts: Translations<typeof es> = { es, en };

export const viewport: Viewport = { themeColor: "#fbfcff" };

export async function generateMetadata({ params }: LayoutProps<"/[lang]">): Promise<Metadata> {
  const { lang } = await params;
  if (!isLanguage(lang)) notFound();
  const t = texts[lang];
  const { application } = await pageIn(lang);
  const title = t.title.replace("{name}", application.name);
  const description = t.description;
  const address = addressIn(lang);
  const image = { url: new URL(`/img/share-${lang}.png`, address), width: 1200, height: 630, alt: t.image };
  return {
    title,
    description,
    alternates: { canonical: address, languages: TRANSLATED_ADDRESSES },
    openGraph: {
      type: "website",
      url: address,
      images: image,
      siteName: application.name,
      locale: LOCALES[lang],
      alternateLocale: LOCALES[otherThan(lang)],
      title,
      description,
    },
    twitter: { card: "summary_large_image" },
    icons: "/icon.svg",
  };
}

export default async function Layout({ children, params }: LayoutProps<"/[lang]">) {
  const { lang } = await params;
  if (!isLanguage(lang)) notFound();
  return (
    <html lang={lang} className={figtree.variable} data-scroll-behavior="smooth">
      {/* Extensions such as Grammarly add attributes here before React loads. It only covers this tag. */}
      <body id="top" suppressHydrationWarning>
        {children}
      </body>
    </html>
  );
}
