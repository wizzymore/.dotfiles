---
name: dotconfig-import-config
description: Import, repair, or remove an application's settings in the dotfiles repository with `dotconfig link`. Use when the user wants an app's config managed by dotfiles (dotconfig, dotlink), to capture GUI settings, to track Zed extensions, or to stop managing an app's config.
version: 0.2.0
author: Cristian Bilu, Hermes Agent
license: MIT
platforms: [linux, macos, windows]
metadata:
  hermes:
    tags: [dotfiles, config-import, dotconfig]
    related_skills: [dotconfig-maintenance]
---

# Import application configuration

Use this procedure to add, repair, or remove a managed application configuration. Imports rely on the repository's `dotconfig link` command; it does not run full machine setup.

## When to Use

- Import or repair an application config under this repository's `links/`.
- Capture GUI overrides using an application's supported export.
- Stop managing an application's config.
- Don't use for installer code, CLI, or RON schema changes; use `dotconfig-maintenance`.

## Procedure

1. Locate the repository in the workspace or at `~/.dotfiles`; read `AGENTS.md`. The executable is `dotconfig` even if the user calls it dotlink or dotfiles.
2. Inspect the installed app's config and official documentation if paths, formats, config layers, or export behavior are uncertain. Separate curated settings and GUI overrides from caches, history, and runtime state. App notes: [Noctalia](references/noctalia.md), [Zed](references/zed.md).
3. Check `dotconfig --help` and the relevant source before relying on a potentially stale binary. Reinstall it with `just` if `dotconfig.rs` is newer than the installed binary; `just` only builds and installs. Do not run bare `dotconfig` (without `link` or `--dry-run`); it applies the full machine configuration.
4. Preview the exact import, inspect its output, and only then perform the authorized operation:

   ```sh
   dotconfig link /absolute/path/to/app-config --dry-run
   dotconfig link /absolute/path/to/app-config
   ```

   The same command imports a single file, such as `dotconfig link /absolute/path/to/app.conf`; it is stored as `links/app.conf`. If using another config file, put `--config /path/to/dotconfig.ron` before `link`.
5. Confirm the import: the original path is a symlink to `links/<name>`, contents are preserved, and RON contains exactly one matching platform entry. Note any app portability warnings and whether later GUI edits need another export.

## Destinations

Imports of files and directories must remain below the user's home after resolving parent symlinks. Reject the home itself, repository overlaps, name or destination conflicts, and symlinks that do not resolve into `links/`. Preserve the source basename. New entries enable only the current OS and omit the other platform fields; use the deepest supported placeholder (for example `%HOME%/src/test` or `%CONFIG%/test`). Preserve other-platform destinations when extending an existing RON entry. To enable another platform by hand, add only its field, e.g. `linux: "%HOME%/.ssh/config"`, and create the link or let setup create it. A correct existing symlink can be registered by rerunning `link`.

When the destination directory already holds app-managed content (for example `~/.claude/skills/synced`), link individual children rather than the whole directory so the app's own files never move into the repository.

Private material (secrets, SSH config, licences, Claude Code projects) belongs in the `links/private` submodule, which is a separate Git repository. Never store private keys or credentials there either; keep them on the machine (e.g. `~/.ssh/keys`, mode 600) and ignore their paths in the submodule's `.gitignore`.

## Removing an Application

Only when asked:

1. For each linked destination on this machine, replace the symlink with a real copy of its target (`rm` the link, then `cp -a links/<name> <destination>`) so the app keeps working, unless the user asks to delete it locally too.
2. Remove the RON entry, `git rm -r links/<name>`, and delete any leftover untracked files there. For private files, run `git rm` inside `links/private` and add the path to its `.gitignore`.
3. Search `AGENTS.md`, `links/skills/`, and other configs for references and update or report them; leave other apps' mentions (e.g. a terminal name in a window manager config) unless asked.
4. Run `dotconfig --dry-run` and confirm no errors or remaining entries.
5. Tell the user that other machines keep a dangling symlink after pulling and how to save a copy first, and that removed files remain in Git history (rewrite history and rotate any secrets if that matters).

## Recovery

Only reset an import when explicitly requested. Verify its symlink target and preserve a recoverable snapshot first; restore the original directory, remove only its RON entry, then rerun `link`. Confirm dry-run changed neither directory nor RON.

## Verification

An import is complete only after checking preserved contents, the exact symlink target, and exactly one appropriate platform entry in `dotconfig.ron`. A removal is complete when the dry-run is clean and local data is preserved or deleted as the user chose.
