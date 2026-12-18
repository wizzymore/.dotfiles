set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

# Apply the configuration with the installed dotconfig
default:
    dotconfig

# Install the release binary into Cargo's bin directory, then remove release build artifacts
install:
    cargo install --path . --locked
    cargo clean --release
