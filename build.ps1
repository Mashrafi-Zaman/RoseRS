# Tests, release build and installer. Output: dist\RoseRS-setup.exe
Set-Location $PSScriptRoot
cargo test; if ($LASTEXITCODE) { exit 1 }
cargo build --release; if ($LASTEXITCODE) { exit 1 }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\RoseRS.exe dist\RoseRS.exe -Force
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer.iss
