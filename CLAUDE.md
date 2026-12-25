# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Native Windows 11 app (Rust, WinUI 3 through `windows-reactor`) that disables services, telemetry and AI features and cleans up files.

## Commands

```
make                                          # target/release/limpiador-windows.exe (close the app first)
make installer                                # needs Inno Setup
cargo test --workspace                        # no elevation needed
cargo test -p cleaner-core <test_name>        # a single test; also cleaner-windows, cleaner-i18n, limpiador-windows
cargo fmt && cargo clippy --workspace --all-targets
```

Do not run `make install`, `examples/admin_check` or the ignored tests in `crates/windows/tests/apps.rs` without asking: they elevate, or close real applications.

## Architecture

- `crates/core` holds the rules and the ports and has no dependencies; `crates/windows` implements the ports; `src/` is the window, and `src/machine.rs` is the only place that connects them.
- The window never runs elevated. It launches the same executable with arguments (`crates/core/src/commands.rs`), which looks every item up again and trusts only its identifier.
- Every reversible change goes through `engine.rs`, which stores a backup before applying it. What cannot be undone goes through `cleanup`.
- Stored paths, field names and identifiers (some in Spanish) must not change: they are needed to undo past changes.

## Rules

- Code, comments, tests and commits in English. Visible text only in `crates/i18n/locales/{es,en}.json`; tests fail on missing or unused keys.
- New `.md` files go in `docs/`.
- Commit locally; push only when asked.

## Read when needed

- `docs/CONTEXT.md`: current state, known traps and pending work. Read it when resuming.
- `docs/MEMORY.md`: decisions and why. Update it when one changes.
- `docs/ARCHITECTURE.md`: before adding a feature.
- `docs/PRODUCT.md`: before changing what the user sees.
