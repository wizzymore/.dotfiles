# Repository Guidelines

## Project Structure

This repository manages personal configuration across macOS, Linux, and Windows. The Rust installer and its unit tests live in `dotconfig.rs`; `dotconfig.ron` defines dependencies, symlinks, copies, fonts, and commands to run after setup (such as global Git aliases). Fonts are copied like `copies`; on Windows each `.ttf`/`.otf` is also registered under `HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts` and loaded for the current session. `Cargo.toml` and `Cargo.lock` describe the Rust binary. Machine configuration files and assets live under `links/`, grouped by application (for example, `links/nvim/`, `links/zed/`, and `links/ZSH/`). Private files (licences, secrets, SSH config, and Claude Code projects) live in the `links/private` submodule, backed by the private `dotfiles-private` repository; clone with `--recurse-submodules` or run `git submodule update --init` before setup, because missing sources make setup fail. `Brewfile` lists optional macOS packages. Do not add downloaded dependencies or generated build output to the repository. There is no README: keep usage documentation in `AGENTS.md` and do not recreate a README.

## Build, Run, and Verify

- On a new machine run `./bootstrap.sh` (macOS, Linux) or `powershell -ExecutionPolicy Bypass -File bootstrap.ps1` (Windows) once. It needs nothing but the system shell: it installs Rust with rustup (`-y`) when `cargo` is missing, installs `dotconfig`, and installs `just` when it is missing. Setup then keeps `just` updated as a Cargo dependency in `dotconfig.ron`.
- `just` runs `cargo install --path . --locked` to install the release binary into Cargo's bin directory (normally `~/.cargo/bin`), then runs `cargo clean --release` to remove release build artifacts; it does not apply configuration. Debug artifacts stay in `target/debug` for later test and build runs. Reinstall after changing `dotconfig.rs` or the RON schema, because an older installed binary ignores newer sections.
- `dotconfig` runs normal setup. Use `dotconfig --dry-run` for a preview and `dotconfig link /path/to/directory` or `dotconfig link /path/to/file` for a single import.
- `just zed-extensions` compares Zed's `auto_install_extensions` in `links/zed/settings.json` with the extensions installed on this machine and fails on any difference; set `ZED_EXTENSIONS_DIR` when Zed runs elsewhere (for example the Windows app from WSL).
- `cargo build --locked` builds the installer.
- `cargo run -- --dry-run` previews the configured actions without applying them.
- `cargo run -- --config /path/to/dotconfig.ron --dry-run` previews another configuration; its source paths are relative to that file.
- `cargo test --locked` runs the unit tests in `dotconfig.rs`.
- `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings` check formatting and lints.

Review the dry-run output before applying configuration on a machine. Installer dependencies in `dotconfig.ron` may execute shell commands.

## Importing Application Configuration

Use `dotconfig link` to import a directory or a single file; the executable is named `dotconfig`, even when the user calls it dotlink or dotfiles. The command moves the path into `links/` under its existing name, creates its symlink back, and registers it in `dotconfig.ron`. Moving files and making a symlink alone does not complete an import.

Only files and directories below the current user's home are accepted. Resolve parent symlinks to prevent escapes; reject the home directory itself, repository overlaps, conflicting names or destinations, and symlinks that do not resolve into `links/`. New entries enable only the current OS and omit other OS destinations. Use the deepest matching supported placeholder: `%HOME%/src/test`, `%CONFIG%/test`, or a matching data or documents placeholder. Preserve any existing destinations for other platforms when extending an entry.

Check official application documentation and the local installation for config layers, GUI overrides, and state. Capture user settings using the app's supported export when appropriate; preserve runtime state separately. Noctalia's curated config is in `~/.config/noctalia`, while GUI overrides are in `~/.local/state/noctalia/settings.toml`; see `links/noctalia/README.md` for the export workflow.

For import changes, maintain dry-run behavior and rollback if symlink creation or the config update fails. Prepare and validate the RON before moving data; replace it atomically. Rerunning on a correct symlink can register an older import without moving contents again. Verify the contents, symlink, and exactly one appropriate platform entry. RON serialization can reformat the file and does not preserve comments. Omit options that have defaults: empty or missing `Os` destinations skip that platform, `Cargo` defaults to `git: None` and `windows: true`, empty `fonts` and `commands` sections and empty command `args` may be left out; serialization omits them too.

The binary embeds its default `dotconfig.ron` path from the build repository. Moving the binary is supported; moving the repository requires rebuilding or `--config`. Config contents remain on disk. Normal setup ends by running each entry in the optional `commands` list, written as `Command(program: "git", args: ["config", "--global", "alias.st", "status"])`. Each command runs on every platform, directly without a shell, after dependencies are installed; a failure is reported and setup continues. Unknown top-level sections, including the old `git_aliases`, are rejected. The single-directory `link` operation does not run full setup.

Each `Bash` dependency names exactly one `check`, either `check: Binary("name")` for a program on `PATH` or `check: Directory("path")` for a path that may use supported placeholders. The command is skipped when that one target exists. Do not reintroduce parallel optional fields; a single required choice prevents a dependency from being skipped by an unrelated match. `Bash` dependencies are skipped on Windows; use `Winget(name: "...", id: "Publisher.Package")` for Windows packages, which installs silently with `winget install --exact` unless `winget list` already finds that exact id, and is skipped on other platforms.

## Claude Code Settings

Claude Code settings have one file per platform: `links/private/claude/settings.linux.json` (linked on Linux and macOS) and `links/private/claude/settings.windows.json` (linked on Windows). Only the top-level keys listed in `CLAUDE_PLATFORM_KEYS` in `dotconfig.rs` (currently `hooks`, which hold platform-specific paths and shells) may differ. Any other change, whether made by hand or written by Claude Code itself (`/config`, plugins, theme, model settings), is common: always apply it to both files in the same commit. When a new setting is genuinely platform-only, add its key to `CLAUDE_PLATFORM_KEYS` instead. `cargo test --locked` fails while the two files drift apart. Integrations such as herdr write their hook into the active settings file; keep their exact command text so a reinstall recognizes the existing hook instead of adding a duplicate.

## Agent Skills

- `links/skills/dotconfig-import-config/SKILL.md` covers importing application settings, including Noctalia's GUI export workflow.
- `links/skills/dotconfig-maintenance/SKILL.md` covers changes to the Rust installer, CLI, RON schema, and build behavior.
- `links/skills/github/SKILL.md` covers GitHub work through the `gh` CLI.
- `links/skills/later/SKILL.md` adds `/later <message>`: a message typed while Claude works that waits until the turn ends instead of steering it.
- Each skill in `links/skills/` is linked to `%HOME%/.claude/skills/<name>` on Linux and macOS by its own `dotconfig.ron` entry, leaving Claude Code's account-synced skills in `~/.claude/skills/synced` untouched; add an entry when adding a skill. Edit the repository sources; if Hermes copies exist under `$HERMES_HOME/skills/`, refresh them too.

## Style and Naming

Use standard Rust formatting (`cargo fmt`), idiomatic Rust `snake_case` for functions and variables, and descriptive names for configuration fields. Keep platform-specific paths in the corresponding `Os` fields in `dotconfig.ron`; use `%HOME%`, `%CONFIG%`, and other supported placeholders instead of personal absolute paths. Keep application settings in their matching `links/` subdirectory. Use two spaces for shell configuration indentation and quote paths that may contain spaces.

## Tests

Add focused Rust unit tests alongside the installer code in `dotconfig.rs`, using temporary directories for filesystem behavior. Name tests for their expected behavior, such as `copy_preserves_conflicts_and_is_repeatable`. Run `cargo test --locked` after changing installer logic, and run `cargo fmt --check` and Clippy before submitting.

## Commits and Pull Requests

Recent commits use short, imperative subjects with initial capitalization and no trailing punctuation (for example, `Remove vendored Rust dependencies`). Keep each commit focused. Agents commit finished, verified work without being asked, but never push unless asked; leave unrelated pre-existing edits out of their commits. Pull requests should explain the user-visible effect, list verification commands and results, and call out platform-specific behavior. Include screenshots only when a visual configuration change benefits from them.
