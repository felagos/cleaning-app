import assert from "node:assert/strict";
import { test } from "node:test";
import { renderToStaticMarkup } from "react-dom/server";
import { LANGUAGES } from "../core/language";
import { Capture, SIZES, type CaptureName } from "../shared/capture/capture";
import { filesIn } from "./files";

test("every size of the captures has its file, and no file is left over", () => {
  const used = new Set<string>();
  for (const name of Object.keys(SIZES) as CaptureName[]) {
    for (const language of LANGUAGES) {
      const html = renderToStaticMarkup(Capture({ name, language, alt: "" }));
      for (const [, file] of html.matchAll(/(\/img\/[^" ,]+)/g)) used.add(`public${file}`);
    }
  }
  assert.deepEqual([...used].sort(), filesIn("public/img").filter((file) => file.endsWith(".webp")).sort());
});
