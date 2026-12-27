# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Native Windows 11 app (Rust, WinUI 3 through `windows-reactor`) that disables services, telemetry and AI features and cleans up files. It lives in `app/`; `landing/` is its landing page: Next.js with Bun, rendered on the server.

## Commands

Run `make` from the root, `cargo` from `app/` and `bun` from `landing/`.

```
make                                          # app/target/release/limpiador-windows.exe (close the app first)
make installer                                # needs Inno Setup
make release                                  # pushes master and uploads the installer to GitHub as a draft
make landing                                  # builds the landing page; landing-start also serves it at :3001, landing-dev at :3000 while editing
cargo test --workspace                        # no elevation needed
cargo test -p cleaner-core <test_name>        # a single test; also cleaner-windows, cleaner-i18n, limpiador-windows
cargo fmt && cargo clippy --workspace --all-targets
bun test && bun run typecheck                 # landing page
```

Do not run `make release` without asking: it publishes. Nor `make install`, `app/examples/admin_check` or the ignored tests in `app/crates/windows/tests/apps.rs`: they elevate, or close real applications.

## Architecture

- `app/crates/core` holds the rules and the ports and has no dependencies; `app/crates/windows` implements the ports; `app/src/` is the window, and `app/src/machine.rs` is the only place that connects them.
- The window never runs elevated. It launches the same executable with arguments (`app/crates/core/src/commands.rs`), which looks every item up again and trusts only its identifier.
- Every reversible change goes through `engine.rs`, which stores a backup before applying it. What cannot be undone goes through `cleanup`.
- Stored paths, field names and identifiers (some in Spanish) must not change: they are needed to undo past changes.

## Rules

- Code, comments, tests and commits in English. Visible text only in `app/crates/i18n/locales/{es,en}.json`; tests fail on missing or unused keys. That of the landing page, in the `es.json` and `en.json` of each section.
- `landing/` has the same architecture as the app: `core` has no dependencies, and only `landing/composition.ts` connects it with `adapters` and `features`. Each section is a folder with its `.tsx`, its `.module.css` and its texts, and does not import another section.
- No paths of a machine in the code or the tests, not even as an example: `app/tests/paths.rs` fails otherwise.
- Dependencies of `landing/` have exact versions, without `^` or `~`.
- New `.md` files go in `docs/`.
- Commit locally; push only when asked.

## Read when needed

- `docs/CONTEXT.md`: current state, known traps and pending work. Read it when resuming.
- `docs/MEMORY.md`: decisions and why. Update it when one changes.
- `docs/ARCHITECTURE.md`: before adding a feature.
- `docs/PRODUCT.md`: before changing what the user sees.
