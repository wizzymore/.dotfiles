set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

default:
    cargo install --path . --locked
    cargo clean --release

