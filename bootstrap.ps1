# First run on a new Windows machine: install Rust, dotconfig, and just.
# Run with: powershell -ExecutionPolicy Bypass -File bootstrap.ps1
# Afterwards use `just` to reinstall dotconfig and `dotconfig` to apply setup.
$ErrorActionPreference = 'Stop'

Set-Location $PSScriptRoot

function Invoke-Checked {
  & $args[0] @($args | Select-Object -Skip 1)
  if ($LASTEXITCODE -ne 0) { throw "$($args -join ' ') failed with exit code $LASTEXITCODE" }
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
  $init = Join-Path $env:TEMP 'rustup-init.exe'
  Invoke-WebRequest -UseBasicParsing 'https://win.rustup.rs/x86_64' -OutFile $init
  try { Invoke-Checked $init -y } finally { Remove-Item $init -ErrorAction SilentlyContinue }
}
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$env:PATH = (Join-Path $cargoHome 'bin') + ';' + $env:PATH

Invoke-Checked cargo install --path . --locked
Invoke-Checked cargo clean --release
if (-not (Get-Command just -ErrorAction SilentlyContinue)) { Invoke-Checked cargo install just }

Write-Host "Bootstrap complete. Open a new terminal, review 'dotconfig --dry-run', then run 'dotconfig'."
