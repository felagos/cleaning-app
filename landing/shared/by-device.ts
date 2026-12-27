"use client";

import { type ReactNode, useSyncExternalStore } from "react";
import { isDisguisedTablet } from "@/core/device";

const never = () => () => {};

/** Corrects in the browser what the server could not know. The rest of phones are recognized before sending the page. */
export function ByDevice({ pc, phone }: { pc: ReactNode; phone: ReactNode }): ReactNode {
  const tablet = useSyncExternalStore(
    never,
    () => isDisguisedTablet(navigator.userAgent, navigator.maxTouchPoints),
    () => false,
  );
  return tablet ? phone : pc;
}
