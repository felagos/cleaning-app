import assert from "node:assert/strict";
import path from "node:path/posix";
import { test } from "node:test";
import { filesIn, read } from "./files";

/** What each layer may import, besides itself. The core has no dependencies at all.
 *  Of Next.js, `shared` may only use its link, which changes the language without loading the page again. */
const LAYERS: Record<string, { layers: string[]; packages: string[] }> = {
  core: { layers: [], packages: [] },
  shared: { layers: ["core"], packages: ["react", "next/link"] },
  features: { layers: ["core", "shared"], packages: ["react"] },
  adapters: { layers: ["core"], packages: ["next"] },
};

function importsOf(file: string): string[] {
  return [...read(file).matchAll(/(?:from|import) "([^"]+)"/g)].map((match) => {
    const target = match[1] ?? "";
    if (target.startsWith("@/")) return target.slice(2);
    return target.startsWith(".") ? path.normalize(path.join(path.dirname(file), target)) : `package:${target}`;
  });
}

for (const [layer, allowed] of Object.entries(LAYERS)) {
  test(`${layer} only knows ${[...allowed.layers, ...allowed.packages].join(", ") || "itself"}`, () => {
    for (const file of filesIn(layer).filter((f) => /\.tsx?$/.test(f))) {
      for (const target of importsOf(file)) {
        const [name = "", inside] = target.split("/");
        // The adapters are the ones that read what is outside of this folder.
        const outside = target.startsWith("../") && layer === "adapters";
        const known = name.startsWith("package:")
          ? [name, target].some((it) => allowed.packages.includes(it.slice("package:".length)))
          : name === layer || allowed.layers.includes(name) || outside;
        assert.ok(known, `${file} imports ${target}`);
        if (layer === "features" && name === "features") {
          assert.equal(inside, file.split("/")[1], `${file} imports another feature: ${target}`);
        }
      }
    }
  });
}

test("each component has its folder, with its own styles", () => {
  for (const file of ["features", "shared"].flatMap(filesIn).filter((f) => f.endsWith(".tsx"))) {
    const folder = path.dirname(file);
    assert.equal(path.basename(file, ".tsx"), path.basename(folder), file);
    assert.ok(filesIn(folder).includes(`${folder}/${path.basename(folder)}.module.css`), `${file} has no styles`);
  }
});
