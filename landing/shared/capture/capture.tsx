import type { Language } from "@/core/language";
import styles from "./capture.module.css";

/** Real captures of the application, with their size. Each one has a narrow version for phones. */
const SIZES = {
  ia: [1134, 991],
  sel: [1604, 1101],
  det: [1604, 1101],
  rev: [1604, 1101],
  adv: [1134, 1181],
} as const;

export type CaptureName = keyof typeof SIZES;

type Props = { name: CaptureName; language: Language; alt: string; first?: boolean };

export function Capture({ name, language, alt, first = false }: Props) {
  const [width, height] = SIZES[name];
  return (
    <picture>
      <source media="(max-width: 43.75em)" srcSet={`/img/${name}-${language}-n.webp`} width={644} height={930} />
      <img
        className={styles.capture}
        src={`/img/${name}-${language}.webp`}
        width={width}
        height={height}
        alt={alt}
        loading={first ? "eager" : "lazy"}
        fetchPriority={first ? "high" : "auto"}
      />
    </picture>
  );
}
