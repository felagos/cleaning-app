/** The only place that connects the core with the outside. A new section is added to `SECTIONS`. */

import { applicationFiles } from "@/adapters/application-files";
import { requestVisitor } from "@/adapters/request-visitor";
import type { Language } from "@/core/language";
import { openPage, type Page } from "@/core/page";
import { Advanced } from "@/features/advanced/advanced";
import { Close } from "@/features/close/close";
import { Functions } from "@/features/functions/functions";
import { Hero } from "@/features/hero/hero";
import { Items } from "@/features/items/items";
import { Programs } from "@/features/programs/programs";
import { Questions } from "@/features/questions/questions";
import { Steps } from "@/features/steps/steps";
import { Undo } from "@/features/undo/undo";
import type { Section } from "@/shared/section";

export { Footer } from "@/features/footer/footer";
export { Header } from "@/features/header/header";
export { NotFound } from "@/features/not-found/not-found";

/** In the order in which they are read. */
export const SECTIONS: readonly Section[] = [Hero, Functions, Steps, Items, Programs, Undo, Advanced, Questions, Close];

export async function pageIn(language: Language): Promise<Page> {
  return openPage(language, applicationFiles, await requestVisitor());
}
