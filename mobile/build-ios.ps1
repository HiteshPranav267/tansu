# Makes mobile\out\Tansu-<version>.ipa for iPhone and iPad (iOS 15 or newer),
# without a Mac. Run mobile\setup-tools.ps1 once before.
#
# The steps follow github.com/iamjrmh/WindowsIPABuilder (clang, lld, zip). It
# can't add a Rust library, Info.plist settings or icons, hence this script.
# The app carries no Apple signature: SideStore adds yours when it installs.

param([string]$Tools = "$HOME\tansu-tools")

$Needs = "ndk", "ios-sdk"
. "$PSScriptRoot\common.ps1"

$src = "$PSScriptRoot\ios"
$sdk = "$Tools\ios-sdk"
$triple = "arm64-apple-ios15.0"
$env:SDKROOT = $sdk
$env:IPHONEOS_DEPLOYMENT_TARGET = "15.0"
$work = New-Work "ipa"
$app = "$work\Tansu.app"
New-Item -ItemType Directory $app | Out-Null

# --- The core, the shell, and both joined ---
$core = Build-Core "aarch64-apple-ios" $triple
Run "$Clang\clang.exe" "--target=$triple" -isysroot $sdk -fobjc-arc -O2 -Wall -Wno-nullability-completeness `
    "-I$PSScriptRoot\core" -c "$src\main.m" -o "$work\main.o"
$rust = (& rustc --print sysroot).Trim()
$lld = Get-ChildItem "$rust\lib\rustlib\*\bin\rust-lld.exe" | Select-Object -First 1
$frameworks = "Foundation", "CoreFoundation", "CoreGraphics", "UIKit", "WebKit", "QuickLook" | ForEach-Object { "-framework", $_ }
Run $lld.FullName -flavor darwin -arch arm64 -platform_version ios 15.0 16.5 -syslibroot $sdk `
    -o "$app\Tansu" "$work\main.o" $core -lSystem -lobjc -lc++ $frameworks -dead_strip -S -adhoc_codesign

# --- The bundle ---
$plist = [IO.File]::ReadAllText("$src\Info.plist").Replace("@VERSION@", $Version).Replace("@BUILD@", "$Build")
[IO.File]::WriteAllText("$app\Info.plist", $plist)
[IO.File]::WriteAllText("$app\PkgInfo", "APPL????")
Copy-Item "$src\icons\*.png" $app

# An .ipa is a zip. Windows knows no "executable" mark, which iOS needs, so
# the list for `tar` says which mode each file gets.
$list = @("#mtree", "Payload type=dir mode=0755", "Payload/Tansu.app type=dir mode=0755")
foreach ($f in Get-ChildItem $app) {
    $mode = if ($f.Name -eq "Tansu") { "0755" } else { "0644" }
    $list += "Payload/Tansu.app/$($f.Name) type=file mode=$mode contents=Tansu.app/$($f.Name)"
}
[IO.File]::WriteAllText("$work\list.mtree", ($list -join "`n") + "`n")
$ipa = "$Out\Tansu-$Version.ipa"
Push-Location $work
try { Run "$env:SystemRoot\System32\tar.exe" --format=zip -cf $ipa "@list.mtree" } finally { Pop-Location }
"{0}  ({1:n1} MB, build {2})" -f $ipa, ((Get-Item $ipa).Length / 1MB), $Build
