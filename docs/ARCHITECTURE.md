# Architecture

```
app/                the application; `cargo` runs from here
  installer/        Inno Setup script; `make installer` builds it and `make install` also installs it
                    third_party.py writes THIRD-PARTY.txt: run it when the dependencies change
  assets/           icon and images of the installer
  src/              the window and the only wiring point (machine.rs)
    pages/          one page per file
  crates/windows/   adapters: they fulfil the ports with the Windows APIs
  crates/i18n/      the words of the window, in Spanish and English
  crates/core/      rules, engine and ports; it does not depend on Windows
landing/            landing page: Next.js with Bun, rendered on the server
  app/              routes: / chooses the language, and /es and /en are the page
  composition.ts    the only wiring point: the sections and the adapters
  features/         a folder per section, with its component, its styles and its texts
  shared/           pieces that several sections use: button, icon, capture, download…
  adapters/         they fulfil the ports: files of the application and request of Next.js
  core/             rules and ports; without React, Next.js or any other package
docs/               documents
```

Dependencies always point towards `core`. Since that crate has no dependencies, the compiler rejects any call to Windows from inside it.

## Adding a feature

1. **Core:** a folder in `app/crates/core/src/` with a type that implements `ReversibleArea`: which identifiers are its own and which steps it proposes. The engine takes care of backing up, restoring and the history.
2. **Wiring:** a line in `AREAS`, in `app/src/machine.rs`.
3. **Page:** a file in `app/src/pages/` that implements `Page` and a line in `all_pages()`. The menu is built from there.
4. **Only if it uses a new part of Windows:** a port in `ports.rs` and its adapter in `app/crates/windows/`.

Whatever deletes with no way back is not a reversible area: it goes through `cleanup`.

## What pages share

Pages do not know each other. Each one publishes what it reads in `Overview` (`app/src/request.rs`): the summary page draws it, and the others use it to offer enabling again what this application disabled. What is enabled now is there too: together with the history, it tells what something else enabled again.

## Progress of a cleanup

`cleanup::Progress` is shared by the thread that deletes and the window. The `Cleaner` adds each file to it and looks at `is_stopped` before the next one; the window reads `now()` every 100 ms. It counts files, not bytes, because that is what the time depends on. The elevated process cannot share it: that stage has no percentage and cannot be stopped.

## Open applications

A cleanup zone with an `app` (a browser, Discord or Visual Studio Code) cannot be cleaned while it is open. The page asks first (close, skip or cancel), and `cleanup::clean` checks each one again just before deleting: one that was opened in between is left out.

- `apps.rs` closes them as a user would. It only ends the process if the user marked the box to force it.
- `browser_history.rs` deletes files in Chrome, Edge and Brave. Firefox keeps history and bookmarks in the same database, so it is edited with the SQLite that comes with Windows, over a temporary copy to go back to if the bookmarks do not match.

## Uninstalling programs

`uninstall` reads the installed programs and looks for what one left. It changes nothing by itself:

- The window opens the uninstaller through `Uninstaller`, never the elevated process, and follows every process it opens, because many continue in a copy. It is over when its entry leaves the Windows list.
- `uninstall::find` runs in the window with what was read before uninstalling. `Places::may_belong_to_a_program` rules out the folders many programs share, whatever an entry declares.
- Registry entries belong to the `registry` area, with its `resto-…` identifiers. The elevated process looks them up in `uninstall::candidates`, so nothing that must stay may appear there. An identifier that names two things removes neither.
- Folders go through `recycle.rs`, which refuses to delete what does not fit in the Recycle Bin. `commands::recycle` first tries with the rights of the user. Those that need more go to the elevated process (`--recycle`), which refuses the links of regular users and applies `may_belong_to_a_program` again, because any program can ask for it.
- Icons are read after the list is on the screen. `uninstall::icon` tries the entry, Windows Installer, a program of its folder named after it and its uninstaller, in that order. Without any, the page draws a generic one.

## Startup programs

Their icons also come after the list. `Startup::icons` takes that of the file each entry opens. If it has none, or if it only opens others (`Update.exe`, `rundll32.exe`), it takes that of the only program installed in its folder. Those of Microsoft Store come from Windows, by the family of the package. The elevated process never asks for them.

## Language

Code, comments and tests are in English. Nothing the user reads is written in the code: it goes in `app/crates/i18n/locales/es.json` and `en.json`, in the i18next file format (nested keys, `{{data}}`, and `_one`/`_other` chosen by `count`). They are embedded in the executable.

- The window uses `tr!("section.key")` or `tr!("section.key", count = n)`.
- The core does not choose words. It returns a `Message`: a key with its data, or a text already final, such as an error written by Windows. That is also what the history stores.
- Catalog items, cleanup zones and leftovers take their texts from their identifier: `catalog.<id>.name`, `zones.<id>.what`…
- The tests fail if a key or its data is missing in one language, if the code uses a key that does not exist, or if a translation is no longer used.

A new language is a file in `locales`, a variant of `Language` and its name in the settings page.

Some words in Spanish are stored on users' machines: the text of `Backup`, the history path and its field names, and identifiers such as `tareas-ceip`, `inicio-…` or `resto-…`. Notes stored by version 0.1.0 are whole sentences in Spanish, and are shown as they are.

## Text size

Everything grows together, icons included. Each piece does it in the way WinUI allows:

- The text of the pages is created in `app/src/ui.rs`, which applies the size each user chose.
- The controls and the icons of the menu take their size from resources that `app/src/text_size.rs` changes.
- Cards and switches have boxes and arrows of a fixed size, so `ui::enlarged` creates them at normal size and enlarges them whole. The text of a control inside must be a `TextBlock` from `ui`.
- Notices, the title of a dialog, the arrow of a list and the button that opens the menu cannot grow, so the application draws its own.

Only the small arrow next to “Cleanup” in the menu keeps its size. `ui::Layout` decides what goes below when there is no room next to it.

## What must not change lightly

- The stored text above, and the format of `Message::to_text`. It is needed to undo past changes. There are tests that pin it down.
- The elevated process only accepts identifiers recognized by an area, and it looks the items up again on its own.
- The elevated process never deletes files by path with `std::fs`. Cleanup goes through `app/crates/windows/src/removal.rs`, and startup shortcuts through `files.rs`, which checks what it opened in the same way: a regular user may swap a folder for a link after it was checked.

## Landing page

It follows the same idea as the application: dependencies point towards `core`, and only `composition.ts` connects the core with the outside. It grows sideways: each section is on its own and does not know the others.

- `core` opens a `Page`: the language, whether it is a phone, the words of the application and the links of its version. A section receives that and nothing else.
- `adapters` read what is outside. Building the page needs the whole repository, because the words and the version of the application come from `app/`.
- Each folder in `features` and `shared` has the `.tsx`, the `.module.css` and, if it has words of its own, an `es.json` and an `en.json`. It may place the components it contains, but not change how they look: for that, they read a custom property that their container sets, such as `--icon-size`.
- `landing/app/globals.css` only has the colors, sizes and basic tags that the whole page shares.
- Only the components marked `"use client"` run in the browser. They receive their texts from the section, so that only those are sent.

To add a section, create its folder in `features` and add it to `SECTIONS`, in `landing/composition.ts`. To read something new from outside, add a port in `landing/core/ports.ts` and its adapter.

Each visit is rendered on the server, which looks at two headers: the language, only at `/`, and the browser. It uses no cookies.

`bun test` fails if a layer imports what it should not, if a section imports another, if a component has no styles of its own, or if a text is missing or no longer used.

## Tests

No file has the path of a machine, not even as an example: `app/tests/paths.rs` fails otherwise. In the core, tests write them with `on_drive!`, for a make-believe machine; elsewhere, they come from the environment.

From `app/`, `cargo test --workspace` needs no elevation and only touches keys, tasks and folders of its own. `cargo run --example admin_check` checks real services and needs an administrator console. The tests that close applications are ignored by default and use a fake one: see `app/crates/windows/tests/apps.rs`.
