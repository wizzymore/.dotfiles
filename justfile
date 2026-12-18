set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

default:
    cargo install --path . --locked
    cargo clean --release

# Compare Zed's auto_install_extensions with the extensions installed on this machine
[unix]
zed-extensions:
    #!/usr/bin/env bash
    set -euo pipefail
    case "$(uname -s)" in
      Darwin) default_dir="$HOME/Library/Application Support/Zed/extensions/installed" ;;
      *) default_dir="${XDG_DATA_HOME:-$HOME/.local/share}/zed/extensions/installed" ;;
    esac
    dir="${ZED_EXTENSIONS_DIR:-$default_dir}"
    if [ ! -d "$dir" ]; then
      echo "No Zed extensions directory at $dir (set ZED_EXTENSIONS_DIR to override)" >&2
      exit 1
    fi
    listed=$(awk '/"auto_install_extensions"/ { found = 1; next } found && /}/ { exit } found' links/zed/settings.json \
      | sed -nE 's/^[[:space:]]*"([^"]+)"[[:space:]]*:[[:space:]]*true.*/\1/p' | sort)
    installed=$(find "$dir" -mindepth 1 -maxdepth 1 -exec basename {} \; | sort)
    unlisted=$(comm -13 <(printf '%s\n' "$listed") <(printf '%s\n' "$installed") | sed '/^$/d')
    missing=$(comm -23 <(printf '%s\n' "$listed") <(printf '%s\n' "$installed") | sed '/^$/d')
    [ -n "$unlisted" ] && printf 'Installed but not in auto_install_extensions:\n%s\n' "$unlisted"
    [ -n "$missing" ] && printf 'In auto_install_extensions but not installed:\n%s\n' "$missing"
    if [ -n "$unlisted$missing" ]; then exit 1; fi
    echo "Zed extensions match auto_install_extensions"

[windows]
[script("powershell.exe", "-NoLogo", "-NoProfile", "-File")]
[extension(".ps1")]
zed-extensions:
    $ErrorActionPreference = "Stop"
    $dir = Join-Path $env:LOCALAPPDATA "Zed\extensions\installed"
    $found = $false
    $listed = foreach ($line in Get-Content "links/zed/settings.json") {
      if ($line -match '"auto_install_extensions"') { $found = $true; continue }
      if ($found -and $line -match '}') { break }
      if ($found -and $line -match '^\s*"([^"]+)"\s*:\s*true') { $Matches[1] }
    }
    $installed = if (Test-Path $dir) { (Get-ChildItem $dir -Directory).Name } else { @() }
    $unlisted = @($installed | Where-Object { $_ -notin $listed } | Sort-Object)
    $missing = @($listed | Where-Object { $_ -notin $installed } | Sort-Object)
    if ($unlisted) { "Installed but not in auto_install_extensions:"; $unlisted }
    if ($missing) { "In auto_install_extensions but not installed:"; $missing }
    if ($unlisted -or $missing) { exit 1 }
    "Zed extensions match auto_install_extensions"
