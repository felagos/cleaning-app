import appEn from "../../app/crates/i18n/locales/en.json";
import appEs from "../../app/crates/i18n/locales/es.json";
import en from "../locales/en.json";
import es from "../locales/es.json";
import type { Language } from "./languages";

/** Texts of the page. If one is missing in a language, the types do not match. */
const page: Record<Language, typeof es & typeof en> = { es, en };

/** Those of the application, so that the names and explanations are always the same in both. */
const app: Record<Language, typeof appEs & typeof appEn> = { es: appEs, en: appEn };

export function textsOf(language: Language) {
  return { t: page[language], app: app[language] };
}
