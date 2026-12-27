import type { Translations } from "@/core/language";
import type { Application } from "@/core/ports";
import en from "../../app/crates/i18n/locales/en.json";
import es from "../../app/crates/i18n/locales/es.json";

const files: Translations<typeof es> = { es, en };

/** Reads the application from its own files, in the folder next to this one. */
export const applicationFiles: Application = {
  // Written by next.config.ts when it is built.
  version: process.env.APP_VERSION ?? "",
  textsIn(language) {
    const { app, categories, catalog, history, programs, registry } = files[language];
    return {
      name: app.name,
      registry: registry.title,
      programs: programs.title,
      categories: { telemetry: categories.telemetry.title, ai: categories.ai.title },
      history,
      items: {
        copilot: catalog.copilot,
        recall: catalog.recall,
        webSearch: catalog["busqueda-web"],
        onlineVoice: catalog["voz-en-linea"],
        offlineMaps: catalog.MapsBroker,
      },
    };
  },
};
