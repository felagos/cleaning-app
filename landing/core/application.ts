/** What an item of the application does and what is lost without it. */
export type Explanation = { name: string; what: string; lose: string };

/** Words of the application that the page repeats, so that both always say the same. */
export type ApplicationTexts = {
  name: string;
  registry: string;
  programs: string;
  categories: { telemetry: string; ai: string };
  history: { title: string; disabled: string; undone: string; undo: string; undoAll: string };
  items: Record<"copilot" | "recall" | "webSearch" | "onlineVoice" | "offlineMaps", Explanation>;
};
