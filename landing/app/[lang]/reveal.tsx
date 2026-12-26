"use client";

import { useEffect } from "react";

const isBelow = (element: Element) => element.getBoundingClientRect().top >= innerHeight;

/** Makes what is still below the screen wait, and lets it in when the scroll reaches it. What is already in sight
 *  never hides: of a section that shows only its title, just the rest waits. */
export function Reveal({ of }: { of: string }) {
  useEffect(() => {
    const waiting = [...document.querySelectorAll<HTMLElement>(`#${of} > section:not(:first-child)`)]
      .flatMap((section) => (isBelow(section) ? [section] : [...section.querySelectorAll<HTMLElement>(":scope > *")]))
      .filter(isBelow);
    const observer = new IntersectionObserver(
      (entries) => {
        for (const { isIntersecting, target } of entries) {
          if (!isIntersecting) continue;
          (target as HTMLElement).dataset.reveal = "shown";
          observer.unobserve(target);
        }
      },
      { rootMargin: "0px 0px -4% 0px" },
    );
    for (const element of waiting) {
      element.dataset.reveal = "waiting";
      observer.observe(element);
    }
    return () => {
      observer.disconnect();
      for (const element of waiting) delete element.dataset.reveal;
    };
  }, [of]);
  return null;
}
