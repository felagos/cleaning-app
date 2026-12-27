import { readFileSync } from "node:fs";
import path from "node:path";
import type { NextConfig } from "next";

// The texts and the version of the application are read from its folder, next to this one.
const repository = path.resolve(import.meta.dirname, "..");
const cargo = readFileSync(path.join(repository, "app", "Cargo.toml"), "utf8");
const version = /^\[package\][^[]*?^version = "([^"]+)"/ms.exec(cargo)?.[1];
if (!version) throw new Error("The version is not in app/Cargo.toml");

// HSTS is missing because it needs HTTPS: it belongs to the hosting.
const security = [
  // Nobody can show the page inside theirs, to pass off another installer as this one.
  { key: "Content-Security-Policy", value: "frame-ancestors 'none'" },
  { key: "X-Content-Type-Options", value: "nosniff" },
  // Other sites do not learn where their visitors come from.
  { key: "Referrer-Policy", value: "same-origin" },
];

const config: NextConfig = {
  // Without these two, `next dev` writes an AGENTS.md here: the documents of the project go in docs.
  agentRules: false,
  // `global-not-found.tsx` answers for what is not a page: with the language in the address, there is no other layout.
  // The styles are small and go inside the page, which is not drawn until they arrive.
  experimental: { agentUpgrade: false, globalNotFound: true, inlineCss: true },
  env: { APP_VERSION: version },
  // What takes the place of the language without being one goes there too, or it would arrive empty without JavaScript.
  rewrites: async () => [{ source: "/:other((?!(?:es|en)$)[^/]+)", destination: "/not/found" }],
  headers: async () => [{ source: "/:path*", headers: security }],
  outputFileTracingRoot: repository,
  poweredByHeader: false,
  turbopack: {
    root: repository,
    // Next.js always includes these, although the browsers that it supports already have almost all of them.
    resolveAlias: { "../build/polyfills/polyfill-module": "./polyfills.js" },
  },
};

export default config;
