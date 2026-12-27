# After `npm run tauri build`: wraps the installer in its window, puts it in release/, and makes release/Quibble, which runs as is
# with the speech model included. Add -Zip for the file to upload.
param([switch]$Zip)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$out = Join-Path $root "release/Quibble"
$version = (Get-Content "$root/src-tauri/tauri.conf.json" -Raw | ConvertFrom-Json).version
New-Item -ItemType Directory -Force "$out/models/parakeet" | Out-Null
# A running copy can't be overwritten, but it can be moved aside.
Remove-Item "$out/*.old" -ErrorAction Ignore
if (Test-Path "$out/Quibble.exe") { Move-Item "$out/Quibble.exe" "$out/Quibble-$(Get-Random).old" }
Copy-Item "$root/src-tauri/target/release/quibble.exe" "$out/Quibble.exe"
foreach ($f in "silero_vad.onnx", "parakeet/encoder.int8.onnx", "parakeet/encoder.int8.weights", "parakeet/decoder.int8.onnx", "parakeet/joiner.int8.onnx", "parakeet/tokens.txt", "parakeet/README.md") {
  $to = "$out/models/$f"
  if (-not (Test-Path $to) -or (Get-Item $to).Length -ne (Get-Item "$root/models/$f").Length) { Copy-Item "$root/models/$f" $to -Force }
}
Copy-Item "$root/LICENSE", "$root/README.md" $out -Force
Remove-Item "$out/*.old" -ErrorAction Ignore
$env:QUIBBLE_PAYLOAD = "$root/src-tauri/target/release/bundle/nsis/Quibble_${version}_x64-setup.exe"
$ErrorActionPreference = "Continue"; & cargo build --release --quiet --manifest-path "$root/setup/Cargo.toml" --target-dir "$root/setup/target"; $ErrorActionPreference = "Stop"
if ($LASTEXITCODE) { throw "The installer's window could not be built." }
Copy-Item "$root/setup/target/release/quibble-setup.exe" "$root/release/Quibble-Setup.exe" -Force
if ($Zip) { Push-Location "$root/release"; Remove-Item Quibble-portable.zip -ErrorAction Ignore; & "$env:SystemRoot/System32/tar.exe" -a -cf Quibble-portable.zip --exclude "*.old" Quibble; Pop-Location }
