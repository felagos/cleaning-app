# Architecture

```
src/              the window and the only wiring point (machine.rs)
  pages/          one page per file
crates/windows/   adapters: they fulfil the ports with the Windows APIs
crates/i18n/      the words of the window, in Spanish and English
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

Code, comments and tests are in English. Nothing the user reads is written in the code: it goes in `crates/i18n/locales/es.json` and `en.json`, in the i18next file format (nested keys, `{{data}}`, and `_one`/`_other` chosen by `count`). They are embedded in the executable.

- The window uses `tr!("section.key")` or `tr!("section.key", count = n)`.
- The core does not choose words. It returns a `Message`: a key with its data, or a text already final, such as an error written by Windows. That is also what the history stores.
- Catalog items, cleanup zones and leftovers take their texts from their identifier: `catalog.<id>.name`, `zones.<id>.what`…
- The tests fail if a key or its data is missing in one language, if the code uses a key that does not exist, or if a translation is no longer used.

A new language is a file in `locales`, a variant of `Language` and its name in the settings page.

Some words in Spanish are stored on users' machines: the text of `Backup`, the history path and its field names, and identifiers such as `tareas-ceip`, `inicio-…` or `resto-…`. Notes stored by version 0.1.0 are whole sentences in Spanish, and are shown as they are.

## Text size

All the text of the pages is created in `src/ui.rs`, which applies the size each user chose. The WinUI controls take theirs from `src/text_size.rs`. Two of them cannot grow, so notices are drawn in `ui::notice`, and the title of a dialog moves into its content when the text is enlarged. `ui::Layout` decides what goes below when there is no room next to it.

## What must not change lightly

- The stored text above, and the format of `Message::to_text`. It is needed to undo past changes. There are tests that pin it down.
- The elevated process only accepts identifiers recognized by an area, and it looks the items up again on its own.

## Tests

`cargo test --workspace` needs no elevation and only touches keys, tasks and folders of its own. `cargo run --example admin_check` checks real services and needs an administrator console.
