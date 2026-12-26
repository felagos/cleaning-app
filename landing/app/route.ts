import { preferredLanguage } from "@/core/language";

/** The page is at /es and /en: here only the language is chosen. */
export function GET(request: Request) {
  const language = preferredLanguage(request.headers.get("accept-language"));
  return new Response(null, { status: 307, headers: { Location: `/${language}`, Vary: "Accept-Language" } });
}
