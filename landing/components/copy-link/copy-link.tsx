"use client";

import { useState } from "react";
import { Button } from "@/components/button/button";
import styles from "./copy-link.module.css";

type Props = { label: string; note: string; copied: string; failed: string; wide: boolean };

export function CopyLink({ label, note, copied, failed, wide }: Props) {
  const [result, setResult] = useState("");

  async function copy() {
    const address = location.href.split("#")[0] ?? location.href;
    try {
      await navigator.clipboard.writeText(address);
      setResult(copied);
    } catch {
      setResult(`${failed} ${address}`);
    }
  }

  return (
    <div>
      <Button onClick={copy} wide={wide}>
        {label}
      </Button>
      <div className={result ? `${styles.messages} ${styles.copied}` : styles.messages}>
        <p className={styles.note}>{note}</p>
        <p className={styles.result} role="status">
          {result}
        </p>
      </div>
    </div>
  );
}
