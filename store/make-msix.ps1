# يحزم البرنامج المبني بصيغة MSIX للرفع إلى متجر مايكروسوفت (المتجر يوقعها بنفسه)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$id = Get-Content "$PSScriptRoot/identity.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$version = (Get-Content "$root/src-tauri/tauri.conf.json" -Raw -Encoding UTF8 | ConvertFrom-Json).version + ".0"

$stage = "$root/target/msix"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item "$stage/Assets" -ItemType Directory -Force | Out-Null
Copy-Item "$root/target/release/mizan-pos.exe" $stage
Copy-Item "$PSScriptRoot/assets/*.png" "$stage/Assets"

$xml = Get-Content "$PSScriptRoot/AppxManifest.xml" -Raw -Encoding UTF8
foreach ($k in "Name", "Publisher", "PublisherDisplayName", "DisplayName") {
  $xml = $xml.Replace("{$k}", [Security.SecurityElement]::Escape($id.$k))
}
$xml = $xml.Replace("{Version}", $version)
[IO.File]::WriteAllText("$stage/AppxManifest.xml", $xml, (New-Object Text.UTF8Encoding $false))

$tool = Get-ChildItem "${env:ProgramFiles(x86)}/Windows Kits/10/bin/10.*/x64/makeappx.exe" |
  Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $tool) { throw "makeappx.exe not found: install the Windows 10/11 SDK" }
$out = "$root/target/MizanPOS_$version.msix"
& $tool.FullName pack /o /d $stage /p $out
if ($LASTEXITCODE -ne 0) { throw "makeappx failed" }
Write-Host "Created $out"
