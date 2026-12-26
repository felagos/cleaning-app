import styles from "./brand.module.css";

export function Brand({ name, size }: { name: string; size: number }) {
  return (
    <a className={styles.brand} href="#top">
      <img src="/icon.svg" width={size} height={size} alt="" />
      {name}
    </a>
  );
}
