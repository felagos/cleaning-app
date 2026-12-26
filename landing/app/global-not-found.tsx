import type { Metadata } from "next";
import { NotFound } from "@/composition";
import { figtree } from "./fonts/figtree";
import "./globals.css";

export const metadata: Metadata = { title: "404", icons: "/icon.svg" };

/** For every address that is not a page. It does not go through the layout. */
export default function GlobalNotFound() {
  return (
    <html lang="en" className={figtree.variable}>
      {/* As in the layout, for the extensions that add attributes. */}
      <body suppressHydrationWarning>
        <NotFound />
      </body>
    </html>
  );
}
