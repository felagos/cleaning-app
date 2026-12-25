import { readFileSync } from "node:fs";
import path from "node:path";
import type { NextConfig } from "next";

// The texts and the version of the application are read from its folder, next to this one.
const repository = path.resolve(import.meta.dirname, "..");
const cargo = readFileSync(path.join(repository, "app", "Cargo.toml"), "utf8");
const version = /^\[package\][^[]*?^version = "([^"]+)"/ms.exec(cargo)?.[1];
if (!version) throw new Error("The version is not in app/Cargo.toml");

const config: NextConfig = {
  // Without these two, `next dev` writes an AGENTS.md here: the documents of the project go in docs.
  agentRules: false,
  experimental: { agentUpgrade: false },
  env: { APP_VERSION: version },
  outputFileTracingRoot: repository,
  poweredByHeader: false,
  turbopack: { root: repository },
};

export default config;
