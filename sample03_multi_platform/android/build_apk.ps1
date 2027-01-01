param(
    [string[]]$Abis = @("x86_64", "arm64-v8a"),
    [switch]$Release,
    [switch]$SkipRustBuild,
    [switch]$Run
)

$ErrorActionPreference = "Stop"

$androidDir = if ($PSScriptRoot) { $PSScriptRoot } else { (Get-Location).Path }
$repoRoot = (Resolve-Path (Join-Path $androidDir "..\..")).Path
$manifest = Join-Path $androidDir "AndroidManifest.xml"
$unalignedApk = Join-Path $androidDir "unaligned.apk"
$alignedApk = Join-Path $androidDir "aligned.apk"
$signedApk = Join-Path $androidDir "sample03_debug.apk"

$sdkRoot = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { Join-Path $env:LOCALAPPDATA "Android\Sdk" }
$bt = Join-Path $sdkRoot "build-tools\37.0.0"
$platform = Join-Path $sdkRoot "platforms\android-36\android.jar"
$jbr = "C:\Program Files\Android\Android Studio\jbr"
if ((Test-Path $jbr) -and -not $env:JAVA_HOME) {
    $env:JAVA_HOME = $jbr
}
$keystore = Join-Path $env:USERPROFILE ".android\debug.keystore"
$packageName = "com.example.sample03_multi_platform"
$libName = "libsample03_multi_platform.so"
$profileDir = if ($Release) { "release" } else { "debug" }

$abiToTarget = @{
    "x86_64"      = "x86_64-linux-android"
    "arm64-v8a"   = "aarch64-linux-android"
    "armeabi-v7a" = "armv7-linux-androideabi"
    "x86"         = "i686-linux-android"
}

$Abis = @($Abis | ForEach-Object { $_ -split "," } | ForEach-Object { $_.Trim() } | Where-Object { $_ })

foreach ($abi in $Abis) {
    if (-not $abiToTarget.ContainsKey($abi)) {
        throw "Unsupported ABI: $abi"
    }
}

if (-not $SkipRustBuild) {
    $ndkArgs = @()
    foreach ($abi in $Abis) {
        $ndkArgs += "-t"
        $ndkArgs += $abi
    }
    $ndkArgs += @("build", "-p", "sample03_multi_platform", "--lib")
    if ($Release) {
        $ndkArgs += "--release"
    }

    Write-Host "Building Rust library: cargo ndk $($ndkArgs -join ' ')"
    Push-Location $repoRoot
    try {
        & cargo ndk @ndkArgs
        if ($LASTEXITCODE -ne 0) {
            throw "cargo ndk failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

Remove-Item $unalignedApk, $alignedApk, $signedApk, "$signedApk.idsig" -ErrorAction SilentlyContinue

Write-Host "Linking manifest with aapt2..."
& (Join-Path $bt "aapt2.exe") link -o $unalignedApk -I $platform --manifest $manifest
if ($LASTEXITCODE -ne 0) {
    throw "aapt2 link failed with exit code $LASTEXITCODE"
}

Write-Host "Packing native libraries..."
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::Open($unalignedApk, [System.IO.Compression.ZipArchiveMode]::Update)
try {
    foreach ($abi in $Abis) {
        $target = $abiToTarget[$abi]
        $soPath = Join-Path $repoRoot "target\$target\$profileDir\$libName"
        if (-not (Test-Path $soPath)) {
            throw "Missing .so file: $soPath"
        }
        $entryName = "lib/$abi/$libName"
        Write-Host "  Adding $entryName"
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $zip,
            $soPath,
            $entryName,
            [System.IO.Compression.CompressionLevel]::NoCompression
        ) | Out-Null
    }
} finally {
    $zip.Dispose()
}

Write-Host "Aligning APK with zipalign..."
& (Join-Path $bt "zipalign.exe") -P 16 -f 4 $unalignedApk $alignedApk
if ($LASTEXITCODE -ne 0) {
    throw "zipalign failed with exit code $LASTEXITCODE"
}

Write-Host "Signing APK with apksigner..."
& (Join-Path $bt "apksigner.bat") sign `
    --ks $keystore `
    --ks-pass pass:android `
    --key-pass pass:android `
    --out $signedApk `
    $alignedApk
if ($LASTEXITCODE -ne 0) {
    throw "apksigner failed with exit code $LASTEXITCODE"
}

Write-Host "Done: $signedApk"

if ($Run) {
    Write-Host "Installing and launching on connected device..."
    & adb shell am force-stop $packageName
    & adb install -r $signedApk
    if ($LASTEXITCODE -ne 0) {
        throw "adb install failed with exit code $LASTEXITCODE"
    }
    & adb logcat -c
    & adb shell am start -n "$packageName/android.app.NativeActivity"
}
