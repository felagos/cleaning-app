import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import { notFound } from "next/navigation";
import { pageIn } from "@/composition";
import { isLanguage, type Translations } from "@/core/language";
import en from "./en.json";
import es from "./es.json";
import "../globals.css";

const texts: Translations<typeof es> = { es, en };

const figtree = localFont({ src: "../fonts/figtree-latin.woff2", weight: "300 900", variable: "--font" });

export const viewport: Viewport = { themeColor: "#fbfcff" };

export async function generateMetadata({ params }: LayoutProps<"/[lang]">): Promise<Metadata> {
  const { lang } = await params;
  if (!isLanguage(lang)) notFound();
  const t = texts[lang];
  const { application } = await pageIn(lang);
  const title = t.title.replace("{name}", application.name);
  const description = t.description;
  return { title, description, openGraph: { title, description }, icons: "/icon.svg" };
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
