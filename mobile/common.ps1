# Shared by build-android.ps1 and build-ios.ps1.

$ErrorActionPreference = "Stop"
$Repo = Split-Path $PSScriptRoot
$Out = "$PSScriptRoot\out"
$Clang = "$Tools\ndk\toolchains\llvm\prebuilt\windows-x86_64\bin"
$Version = (Get-Content "$Repo\src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json).version
# Goes up with every commit, so a newer build installs over an older one.
$Build = [int](git -C $Repo rev-list --count HEAD)

foreach ($part in $Needs) {
    if (-not (Test-Path "$Tools\$part\.ready")) { throw "$part is missing: run mobile\setup-tools.ps1 first" }
}

# Runs a program and stops the script if it fails.
# No named parameters: PowerShell would take a program's own `-p` for one.
function Run {
    $program, $rest = $args
    # Windows PowerShell treats anything a program writes to stderr as an error.
    $ErrorActionPreference = "Continue"
    & $program @rest
    if ($LASTEXITCODE) { throw "$(Split-Path $program -Leaf) failed ($LASTEXITCODE)" }
}

# An empty folder for what is made along the way.
function New-Work([string]$Name) {
    $dir = "$Repo\src-tauri\target\phone\$Name"
    if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
    New-Item -ItemType Directory -Force $dir, $Out | Out-Null
    $dir
}

# The pages, then the Rust core with the pages inside. Returns the library.
function Build-Core([string]$Target, [string]$ClangTarget) {
    Push-Location $Repo
    try {
        Run npm.cmd run build | Out-Host
        # SQLite and zstd are C: tell Rust's build scripts which compiler to use.
        $t = $Target.Replace("-", "_")
        Set-Item "env:CC_$t" "$Clang\clang.exe"
        Set-Item "env:CXX_$t" "$Clang\clang++.exe"
        Set-Item "env:AR_$t" "$Clang\llvm-ar.exe"
        Set-Item "env:CFLAGS_$t" "--target=$ClangTarget"
        Set-Item "env:CXXFLAGS_$t" "--target=$ClangTarget"
        Run cargo rustc --manifest-path src-tauri\Cargo.toml --lib --crate-type staticlib --release `
            --no-default-features --target $Target --target-dir src-tauri\target\phone | Out-Host
    } finally { Pop-Location }
    "$Repo\src-tauri\target\phone\$Target\release\libtansu_lib.a"
}
