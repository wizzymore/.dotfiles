---
name: dotconfig-maintenance
description: Change or fix the Rust dotconfig installer, its CLI, the `dotconfig.ron` schema, the justfile, or bootstrap scripts. Use for new config sections or options, dependency kinds, setup behavior, or build and install changes in the dotfiles repository.
version: 0.2.0
author: Cristian Bilu, Hermes Agent
license: MIT
platforms: [linux, macos, windows]
metadata:
  hermes:
    tags: [dotfiles, rust, installer, dotconfig]
    related_skills: [dotconfig-import-config]
---

# Maintain dotconfig

Use this skill for changes or fixes to the Rust installer, CLI, RON schema, or build behavior. For application settings imports or removals use `dotconfig-import-config`.

## Procedure

1. Read repository `AGENTS.md`; inspect `dotconfig.rs`, `dotconfig.ron`, `Cargo.toml`, `justfile`, and the bootstrap scripts when build behavior changes. Installer code and unit tests share `dotconfig.rs`.
2. Trace the affected behavior and usages. Preserve the invariants below and add focused regression tests alongside the implementation.
3. When the schema changes, migrate `dotconfig.ron` in the same change and compare `cargo run --locked -- --dry-run` output before and after; it should differ only where intended.
4. Run `cargo test --locked`, `cargo fmt --check`, and `cargo clippy --locked --all-targets -- -D warnings` for installer changes.
5. `just` builds and installs the release binary into `~/.cargo/bin`; it does not apply configuration. Run it only when the user needs the changed executable, and tell them to when a schema change makes the installed binary stale. Never run bare `dotconfig` as a check: it performs full setup, installs dependencies, and runs configured commands.
6. Update `AGENTS.md` for user-visible CLI, schema, or build changes (the repository has no README; do not create one), and update the dotconfig skills when their guidance changes. Summarize verification and any remaining platform-specific limits.

## Config Schema

- `symlinks`, `copies`, and `fonts` hold `Location(from, to)` entries; `to` is `String(...)` for every platform or `Os(macos, linux, windows)`, where a missing or empty field skips that platform.
- `dependencies` are `Cargo(name, git, windows)`, `Bash(name, command, check)`, and `Winget(name, id)`.
- `commands` holds `Command(program, args)` entries run after dependencies on every platform. It replaced the old `git_aliases` section; Git aliases are now `git config --global --replace-all alias.<name> <command>` commands.
- `DotConfig` rejects unknown top-level sections so a renamed or misspelled section fails loudly instead of being ignored.

## Behavioral Invariants

- No subcommand runs configured setup; `link <path>` imports only that directory or file and records its platform entry.
- `--dry-run` makes no filesystem or Git configuration changes and executes no installers or commands.
- New optional RON fields have deserialization defaults and are skipped when serializing their default value (`skip_serializing_if`), so configs can omit them and `link` does not write them back. Serialization retains dependencies, commands, copies, fonts, and unrelated platform mappings.
- Each `Bash` dependency names exactly one `check`, `Binary("name")` or `Directory("path")`, and is skipped only when that target exists. Keep the single required choice; parallel optional fields let an unrelated match skip an install.
- Each `commands` entry runs its program directly with arguments, without a shell; failures are reported, counted, and do not stop later commands.
- Imports stay below home after resolving parent symlinks. New destinations enable only the current OS and use the deepest supported placeholder. Never silently overwrite existing RON mappings, stored names, or destinations.
- Prepare and validate RON before moving data. Stage it beside the original for atomic replacement, close handles before renaming, and restore moved data if link creation or config commit fails. A correct symlink can be registered without moving it again.
- The default config path is embedded from `CARGO_MANIFEST_DIR`, while config contents are read from disk. Moving the executable must not change source resolution; `--config` remains an explicit override.

## Testing Guidance

Use temporary directories and injected home paths; never mutate the real home or global Git config in tests. Cover relevant cases such as unchanged dry-runs, omitted defaults, current-OS defaults, content preservation, conflicts, symlink escapes, reruns, and rollback. Test commands with harmless programs (for example `touch` in a temporary directory) rather than `git config --global`. For embedded config paths, test a relocated binary from another working directory with a dry-run and test a separate explicit config override.

Commit finished, verified work without waiting to be asked; never push unless asked. Review pre-existing edits first and keep unrelated changes out of the commit. Changes under `links/private` are a separate repository and need their own commit before the main repository records the submodule.

## Verification

Report actual test, formatting, and Clippy results. Confirm no full configuration setup was applied as part of verification.
