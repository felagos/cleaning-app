# Architecture

```
src/              the window and the only wiring point (machine.rs)
  pages/          one page per file
crates/windows/   adapters: they fulfil the ports with the Windows APIs
crates/core/      rules, engine and ports; it does not depend on Windows
```

Dependencies always point towards `core`. Since that crate has no dependencies, the compiler rejects any call to Windows from inside it.

## Adding a feature

1. **Core:** a folder in `crates/core/src/` with a type that implements `ReversibleArea`: which identifiers are its own and which steps it proposes. The engine takes care of backing up, restoring and the history.
2. **Wiring:** a line in `AREAS`, in `src/machine.rs`.
3. **Page:** a file in `src/pages/` that implements `Page` and a line in `all_pages()`. The menu is built from there.
4. **Only if it uses a new part of Windows:** a port in `ports.rs` and its adapter in `crates/windows/`.

Whatever deletes with no way back is not a reversible area: it goes through `cleanup`.

## Language

Code, comments and tests are in English. Two kinds of text are in Spanish on purpose:

- What the user reads in the window.
- What is already stored on users' machines: the text of `Backup`, the history path and its field names, and identifiers such as `tareas-ceip`, `inicio-…` or `resto-…`.

## What must not change lightly

- The stored text above. It is needed to undo past changes. There are tests that pin it down.
- The elevated process only accepts identifiers recognized by an area, and it looks the items up again on its own.

## Tests

`cargo test --workspace` needs no elevation and only touches keys, tasks and folders of its own. `cargo run --example admin_check` checks real services and needs an administrator console.
