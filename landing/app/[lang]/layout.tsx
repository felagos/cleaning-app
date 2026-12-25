import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import { notFound } from "next/navigation";
import { isLanguage } from "@/lib/languages";
import { textsOf } from "@/lib/texts";
import "../globals.css";

const figtree = localFont({ src: "../fonts/figtree-latin.woff2", weight: "300 900", variable: "--font" });

export const viewport: Viewport = { themeColor: "#fbfcff" };

export async function generateMetadata({ params }: LayoutProps<"/[lang]">): Promise<Metadata> {
  const { lang } = await params;
  if (!isLanguage(lang)) notFound();
  const { t, app } = textsOf(lang);
  const title = t.meta.title.replace("{name}", app.app.name);
  const description = t.meta.description;
  return { title, description, openGraph: { title, description }, icons: "/icon.svg" };
}

export default async function Layout({ children, params }: LayoutProps<"/[lang]">) {
  const { lang } = await params;
  if (!isLanguage(lang)) notFound();
  return (
    <html lang={lang} className={figtree.variable} data-scroll-behavior="smooth">
      <body id="top">{children}</body>
    </html>
  );
}
