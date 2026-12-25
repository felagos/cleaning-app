// Everything can be read and downloaded without this file: it only adds what reacts to the visitor.

// Steps: each button shows its capture.
const steps = document.querySelectorAll("[data-step]");
for (const button of steps) {
  button.addEventListener("click", () => {
    for (const other of steps) other.setAttribute("aria-pressed", String(other === button));
    for (const shot of document.querySelectorAll("[data-shot]")) {
      shot.classList.toggle("current", shot.dataset.shot === button.dataset.step);
    }
  });
}

// Demo of the history.
const list = document.querySelector(".history ul");
const all = document.querySelector(".undo-all");
const undoAll = all.textContent;
const rows = [...list.children];

function setUndone(row, undone) {
  row.classList.toggle("undone", undone);
  row.querySelector(".state").textContent = undone ? list.dataset.undone : list.dataset.disabled;
  row.querySelector("button").disabled = undone;
}

function refresh() {
  const done = rows.every((row) => row.classList.contains("undone"));
  all.textContent = done ? all.dataset.redo : undoAll;
  const status = document.querySelector(".all [role=status]");
  status.textContent = done ? status.dataset.all : "";
  return done;
}

rows.forEach((row) =>
  row.querySelector("button").addEventListener("click", () => {
    setUndone(row, true);
    // A disabled button loses the focus: it goes to the next one that works.
    const next = rows.find((other) => !other.classList.contains("undone"));
    (next?.querySelector("button") ?? all).focus();
    refresh();
  }),
);
all.addEventListener("click", () => {
  const done = refresh();
  for (const row of rows) setUndone(row, !done);
  refresh();
});

// The installer is of no use on a phone: there, the button copies the address of the page.
if (/Android|iPhone|iPad|iPod|Mobile/i.test(navigator.userAgent)) {
  for (const box of document.querySelectorAll(".download")) {
    const link = box.querySelector("[data-download]");
    const needs = box.querySelector(".needs");
    const result = box.querySelector(".result");
    const button = document.createElement("button");
    button.type = "button";
    button.className = link.className;
    button.textContent = link.dataset.copy;
    link.replaceWith(button);
    needs.textContent = needs.dataset.copy;
    button.addEventListener("click", async () => {
      const address = location.href.split("#")[0];
      try {
        await navigator.clipboard.writeText(address);
        result.textContent = result.dataset.copied;
      } catch {
        result.textContent = `${result.dataset.failed} ${address}`;
      }
    });
  }
}
