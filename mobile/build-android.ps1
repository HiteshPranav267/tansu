# Makes mobile\out\Tansu-<version>.apk for 64-bit Android phones and tablets
# (Android 8 or newer). Run mobile\setup-tools.ps1 once before.
#
# The signing key is made on the first run and kept in your user folder
# (.tansu), never in the repo. Back it up: Android only installs an update
# over the old app if both were signed with the same key.

param([string]$Tools = "$HOME\tansu-tools", [string]$Keys = "$HOME\.tansu")

$Needs = "jdk", "build-tools", "platform", "ndk"
. "$PSScriptRoot\common.ps1"

$src = "$PSScriptRoot\android"
$sdk = "$Tools\build-tools"
$api = "$Tools\platform\android.jar"
$env:JAVA_HOME = "$Tools\jdk"
$java = "$Tools\jdk\bin"
$work = New-Work "apk"

# --- Native code: the core and jni.c in one library ---
$core = Build-Core "aarch64-linux-android" "aarch64-linux-android26"
New-Item -ItemType Directory -Force "$work\lib\arm64-v8a", "$work\classes" | Out-Null
Run "$Clang\clang.exe" --target=aarch64-linux-android26 -shared -O2 -Wall -Werror "-I$PSScriptRoot\core" `
    "$src\jni.c" $core -o "$work\lib\arm64-v8a\libtansu.so" -llog -lm -ldl -s `
    "-Wl,--gc-sections" "-Wl,--exclude-libs,ALL" "-Wl,-z,max-page-size=16384" "-Wl,--no-undefined"

# --- Java ---
$code = (Get-ChildItem -Recurse "$src\java" -Filter *.java).FullName
Run "$java\javac.exe" -nowarn "-Xlint:-options" -encoding UTF-8 -source 11 -target 11 -classpath $api -d "$work\classes" $code
$classes = (Get-ChildItem -Recurse "$work\classes" -Filter *.class).FullName
Run "$java\java.exe" -cp "$sdk\lib\d8.jar" com.android.tools.r8.D8 --release --min-api 26 --lib $api --output $work $classes

# --- Resources and packaging ---
Run "$sdk\aapt2.exe" compile --dir "$src\res" -o "$work\res.zip"
Run "$sdk\aapt2.exe" link -I $api --manifest "$src\AndroidManifest.xml" --min-sdk-version 26 `
    --target-sdk-version 34 --version-code $Build --version-name $Version -o "$work\plain.apk" "$work\res.zip"
Push-Location $work
try { Run "$sdk\aapt.exe" add plain.apk classes.dex lib/arm64-v8a/libtansu.so | Out-Null } finally { Pop-Location }
Run "$sdk\zipalign.exe" -f -p 4 "$work\plain.apk" "$work\aligned.apk"

# --- Signing ---
$store = "$Keys\android.jks"
$secret = "$Keys\android-password.txt"
if (-not (Test-Path $store)) {
    New-Item -ItemType Directory -Force $Keys | Out-Null
    $random = New-Object byte[] 24
    [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($random)
    [IO.File]::WriteAllText($secret, [BitConverter]::ToString($random).Replace("-", ""))
    Run "$java\keytool.exe" -genkeypair -keystore $store "-storepass:file" $secret -alias tansu `
        -keyalg RSA -keysize 3072 -validity 12000 -dname "CN=Tansu"
    "New signing key in $Keys. Keep a copy of that folder somewhere safe."
}
$apk = "$Out\Tansu-$Version.apk"
$signer = "$sdk\lib\apksigner.jar"
Run "$java\java.exe" -jar $signer sign --ks $store --ks-pass "file:$secret" --ks-key-alias tansu --out $apk "$work\aligned.apk"
Remove-Item "$apk.idsig" -ErrorAction SilentlyContinue
Run "$java\java.exe" -jar $signer verify $apk
"{0}  ({1:n1} MB, build {2})" -f $apk, ((Get-Item $apk).Length / 1MB), $Build
