"use client";

import { useState } from "react";

type Props = { label: string; note: string; copied: string; failed: string };

/** The installer is of no use on a phone: there, the button copies the address of the page. */
export function CopyLink({ label, note, copied, failed }: Props) {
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
    <div className="download">
      <button type="button" className="button" onClick={copy}>
        {label}
      </button>
      {/* Both take the same place, so that the page does not move. */}
      <div className={result ? "note-or-result copied" : "note-or-result"}>
        <p className="needs">{note}</p>
        <p className="needs result" role="status">
          {result}
        </p>
      </div>
    </div>
  );
}
