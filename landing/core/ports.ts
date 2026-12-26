import type { ApplicationTexts } from "./application";
import type { Language } from "./language";

/** The application this page is about. */
export interface Application {
  readonly version: string;
  textsIn(language: Language): ApplicationTexts;
}

/** Who opens the page. */
export interface Visitor {
  /** How their browser describes itself. Empty if it does not. */
  readonly browser: string;
}
