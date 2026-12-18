# Zed configuration

`links/zed` is linked as the whole Zed config directory (`%CONFIG%/zed` on Linux, `%UNIX_CONFIG%/zed` on macOS, `%DATA%/Zed` on Windows). Zed writes runtime state beside the curated files, so `links/zed/.gitignore` ignores everything and whitelists `settings.json`, `keymap.json`, `tasks.json`, `snippets/`, `themes/`, and `AGENTS.md`. Whitelist any new curated file there.

## Extensions

The extensions directory is downloaded code and is never linked. The list of extensions is tracked in `auto_install_extensions` in `links/zed/settings.json`; Zed installs every entry set to `true` on startup. Removing an entry does not uninstall the extension from machines that already have it.

`just zed-extensions` compares the list with the installed extensions and fails on any difference:

- Linux: `${XDG_DATA_HOME:-~/.local/share}/zed/extensions/installed`
- macOS: `~/Library/Application Support/Zed/extensions/installed`
- Windows: `%LOCALAPPDATA%\Zed\extensions\installed`

Under WSL, Zed is usually the Windows app; check it with
`ZED_EXTENSIONS_DIR=/mnt/c/Users/<user>/AppData/Local/Zed/extensions/installed just zed-extensions`.

`settings.json` is JSONC (comments and trailing commas), so `jq` cannot parse it. Add or remove extensions by editing the list by hand, keeping it alphabetical, then rerun the check.
