"use client";

import { useState } from "react";
import { Button } from "@/shared/button/button";
import styles from "./send-link.module.css";

type Props = { label: string; note: string; copied: string; failed: string; wide: boolean };

/** With the menu of the phone to share. Where there is none, it copies the address. */
export function SendLink({ label, note, copied, failed, wide }: Props) {
  const [result, setResult] = useState("");

  async function send() {
    const address = location.href.split("#")[0] ?? location.href;
    if ("share" in navigator) {
      try {
        await navigator.share({ title: document.title, url: address });
        return;
      } catch (error) {
        // They closed the menu.
        if (error instanceof DOMException && error.name === "AbortError") return;
      }
    }
    try {
      await navigator.clipboard.writeText(address);
      setResult(copied);
    } catch {
      setResult(`${failed} ${address}`);
    }
  }

  return (
    <div>
      <Button onClick={send} wide={wide}>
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
