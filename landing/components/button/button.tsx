import type { ReactNode } from "react";
import styles from "./button.module.css";

type Props = {
  children: ReactNode;
  small?: boolean;
  /** On phones, it takes the whole width. */
  wide?: boolean;
} & ({ href: string } | { onClick: () => void });

/** A link if it leads somewhere, and a button if it does something. */
export function Button({ children, small = false, wide = false, ...action }: Props) {
  const className = [styles.button, small && styles.small, wide && styles.wide].filter(Boolean).join(" ");
  return "href" in action ? (
    <a className={className} href={action.href}>
      {children}
    </a>
  ) : (
    <button type="button" className={className} onClick={action.onClick}>
      {children}
    </button>
  );
}
