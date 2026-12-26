import { headers } from "next/headers";
import type { Visitor } from "@/core/ports";

/** The visitor of the request that is being answered. */
export async function requestVisitor(): Promise<Visitor> {
  return { browser: (await headers()).get("user-agent") ?? "" };
}
