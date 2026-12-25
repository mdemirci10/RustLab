# Build dist/RustLab-<version>-windows-x64.zip for 64-bit Windows.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Split-Path $PSScriptRoot)

$target = 'x86_64-pc-windows-msvc'
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value
$name = "RustLab-$version-windows-x64"
$out = "dist/$name"

# No separate Visual C++ runtime to install.
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --release --locked --target $target -p rustlab -p rustlab-gui

Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $out, "$out.zip"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "target/$target/release/rustlab-gui.exe" "$out/RustLab.exe"
# Windows ignores case in file names, so the terminal version needs another one.
Copy-Item "target/$target/release/rustlab.exe" "$out/rustlab-cli.exe"
Copy-Item LICENSE "$out/LICENSE.txt"
Copy-Item -Recurse examples "$out/examples"
python scripts/notices.py $target "$out/THIRD-PARTY-LICENSES.txt"

Compress-Archive $out "$out.zip"
$hash = (Get-FileHash "$out.zip").Hash.ToLower()
[IO.File]::WriteAllText("$PWD/$out.zip.sha256", "$hash  $name.zip`n")
Write-Output "$hash  $name.zip"
