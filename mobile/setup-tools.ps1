# Downloads what the phone builds need into one folder (about 1.1 GB to
# download, 5 GB on disk). Run it once:
#
#   powershell -ExecutionPolicy Bypass -File mobile\setup-tools.ps1
#
# Delete the folder to undo it. Only the two Rust targets go elsewhere
# (`rustup target remove aarch64-linux-android aarch64-apple-ios`).
#
# Using the Android parts means accepting Google's SDK licence:
# https://developer.android.com/studio/terms

param([string]$Tools = "$HOME\tansu-tools")

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
$tar = "$env:SystemRoot\System32\tar.exe"
$google = "https://dl.google.com/android/repository"

$parts = @(
    @{ Name = "jdk"; Algorithm = "SHA256"; Hash = "eafba0944f777abdc74d5aad16049c9b5a1275b6ce99e2939ba9f7f3e6f08c87"
       Url = "https://github.com/adoptium/temurin17-binaries/releases/download/jdk-17.0.21.1%2B2/OpenJDK17U-jdk_x64_windows_hotspot_17.0.21.1_2.zip" }
    @{ Name = "build-tools"; Algorithm = "SHA1"; Hash = "62cfde1b6fcc3ad12a4d2ba1b537e752768bfd47"
       Url = "$google/build-tools_r34-windows.zip" }
    @{ Name = "platform"; Algorithm = "SHA1"; Hash = "1f2e9478d6a7601425ceaa553311dc43191f103d"
       Url = "$google/platform-34-ext7_r03.zip" }
    @{ Name = "ndk"; Algorithm = "SHA1"; Hash = "56607cbccd3642d4a1991f6bb3114a00f884f426"
       Url = "$google/android-ndk-r27d-windows.zip" }
    @{ Name = "ios-sdk"; Algorithm = "SHA256"; Hash = "5e0fd3f01266cce4ce012d4a99b38eb56578fca40d09edc81cd83dee958202fb"
       Url = "https://github.com/theos/sdks/releases/download/master-146e41f/iPhoneOS16.5.sdk.tar.xz" }
)

# The iOS SDK uses symbolic links, which Windows only lets administrators
# make. Put a copy of the file or folder in the place of each link.
function Copy-Links([string]$Archive, [string]$Into) {
    $links = & $tar -tvf $Archive | Where-Object { $_ -match "^l" } | ForEach-Object {
        if ($_ -match "\s(iPhoneOS\S+) -> (.+)$") { [pscustomobject]@{ At = $Matches[1]; To = $Matches[2] } }
    }
    # A link can lead to another link: go round until nothing changes.
    for ($round = 0; $round -lt 6; $round++) {
        $left = @()
        foreach ($l in $links) {
            $at = Join-Path $Into ($l.At.Substring($l.At.IndexOf("/") + 1))
            $to = [IO.Path]::GetFullPath((Join-Path (Split-Path $at) $l.To))
            if (-not $to.StartsWith([IO.Path]::GetFullPath($Into))) { continue }
            if (Test-Path $to) {
                New-Item -ItemType Directory -Force (Split-Path $at) | Out-Null
                if (Test-Path $at) { continue }
                Copy-Item -Recurse $to $at
            } else { $left += $l }
        }
        if (-not $left) { break }
        $links = $left
    }
    "  links that lead nowhere: $(@($left).Count)"
}

New-Item -ItemType Directory -Force "$Tools\downloads" | Out-Null
foreach ($p in $parts) {
    $home_ = "$Tools\$($p.Name)"
    if (Test-Path "$home_\.ready") { "$($p.Name): already there"; continue }
    $file = "$Tools\downloads\$([IO.Path]::GetFileName($p.Url))"
    if (-not (Test-Path $file)) {
        "$($p.Name): downloading"
        & "$env:SystemRoot\System32\curl.exe" -fsSL --retry 3 -o "$file.part" $p.Url
        if ($LASTEXITCODE) { throw "download failed: $($p.Url)" }
        Move-Item "$file.part" $file
    }
    $hash = (Get-FileHash $file -Algorithm $p.Algorithm).Hash
    if ($hash -ne $p.Hash) { throw "$file isn't the expected file ($hash). Delete it and try again." }
    "$($p.Name): unpacking"
    if (Test-Path $home_) { Remove-Item -Recurse -Force $home_ }
    New-Item -ItemType Directory $home_ | Out-Null
    $ErrorActionPreference = "Continue"   # tar complains about each link
    $said = & $tar -xf $file -C $home_ --strip-components 1 2>&1
    $ErrorActionPreference = "Stop"
    if ($p.Name -eq "ios-sdk") { Copy-Links $file $home_ }
    elseif ($LASTEXITCODE) { throw "couldn't unpack ${file}: $said" }
    New-Item -ItemType File "$home_\.ready" | Out-Null
}

rustup target add aarch64-linux-android aarch64-apple-ios
if ($LASTEXITCODE) { throw "rustup failed" }
"Ready in $Tools"
