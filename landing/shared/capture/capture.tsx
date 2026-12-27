import type { Language } from "@/core/language";
import styles from "./capture.module.css";

/** Real captures of the application, with their size. Each one has a narrow version for phones and others, as wide as
 * `smaller` says, for screens that do not enlarge. `shown` is the width that its section gives it on a wide window. */
export const SIZES = {
  ia: { width: 1134, height: 991, smaller: [660, 780], shown: "min(48.3vw, 48.75rem)" },
  sel: { width: 1604, height: 1101, smaller: [928], shown: "58rem" },
  det: { width: 1604, height: 1101, smaller: [928], shown: "58rem" },
  rev: { width: 1604, height: 1101, smaller: [928], shown: "58rem" },
  adv: { width: 1134, height: 1181, smaller: [710, 840], shown: "min(52vw, 52.5rem)" },
} as const;

export type CaptureName = keyof typeof SIZES;

type Props = { name: CaptureName; language: Language; alt: string; first?: boolean };

export function Capture({ name, language, alt, first = false }: Props) {
  const { width, height, smaller, shown } = SIZES[name];
  const file = `/img/${name}-${language}`;
  const sources = [...smaller.map((w) => `${file}-${w}.webp ${w}w`), `${file}.webp ${width}w`];
  return (
    <picture>
      <source media="(max-width: 43.75em)" srcSet={`${file}-n.webp`} width={644} height={930} />
      <img
        className={styles.capture}
        src={`${file}.webp`}
        srcSet={sources.join(", ")}
        sizes={`(min-width: 68.01em) ${shown}, 85vw`}
        width={width}
        height={height}
        alt={alt}
        loading={first ? "eager" : "lazy"}
        fetchPriority={first ? "high" : "auto"}
      />
    </picture>
  );
}
