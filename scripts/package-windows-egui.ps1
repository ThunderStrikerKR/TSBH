param([switch]$Full, [switch]$ImportProductImages, [switch]$Update,
    [string]$BaselineZip, [string]$ApprovalManifest, [string]$ApprovalSha256,
    [string]$PreparedOcrRoot, [switch]$PrepareOcrInputs, [switch]$PrepareOcrRuntime,
    [string]$InputApprovalSha256)
# Explicit native Windows x64 release packaging. Never launches the application or opens a business DB.
$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
. (Join-Path $PSScriptRoot "ocr-package-identity.ps1")
. (Join-Path $PSScriptRoot "ocr-release-trust.ps1")
. (Join-Path $PSScriptRoot "packaging-python.ps1")
$release = Join-Path $repo "release"
$manifest = Join-Path $repo "egui-app\Cargo.toml"
$nonce = [guid]::NewGuid().ToString("N")
$stage = Join-Path $release ("egui-stage-" + $nonce)
$zipStage = Join-Path $release ("egui-stage-" + $nonce + ".zip")
$toolWork = Join-Path $release ("packaging-tool-work-" + $nonce)
$freshRoot = Join-Path $release ("ocr-fresh-" + $nonce)
$freshInventory = $freshRoot + ".json"
$extracted = Join-Path ([IO.Path]::GetTempPath()) ("BANDO-HUB-" + [char]0xBC30 + [char]0xD3EC + "-" + $nonce)

function Test-OcrBundle([string]$Root) {
    if (!(Test-Path -LiteralPath (Join-Path $Root "runtime\python.exe") -PathType Leaf)) { return $false }
    foreach ($model in @("PP-OCRv5_mobile_det", "korean_PP-OCRv5_mobile_rec")) {
        foreach ($file in @("inference.json", "inference.pdiparams", "inference.yml")) {
            if (!(Test-Path -LiteralPath (Join-Path $Root ("models\" + $model + "\" + $file)) -PathType Leaf)) { return $false }
        }
    }
    return $true
}

Push-Location $repo
try {
    if (![Environment]::Is64BitOperatingSystem -or $env:OS -ne "Windows_NT") { throw "Windows x64 is required." }
    if (!$PrepareOcrInputs -and !$PrepareOcrRuntime -and !(Get-Command cargo.exe -ErrorAction SilentlyContinue)) { throw "Rust Cargo is missing." }
    $packageSection = (Get-Content -LiteralPath $manifest -Raw) -split '(?m)^\[dependencies\]', 2
    $match = [regex]::Match($packageSection[0], '(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"\s*$')
    if (!$match.Success) { throw "Cannot determine the egui package version." }
    $version = $match.Groups[1].Value
    New-Item -ItemType Directory -Path $release -Force | Out-Null
    $inputCandidate = Join-Path $release "ocr-inputs-$version-pinned-pip"
    $inputInventory = $inputCandidate + ".candidate.json"
    $runtimeInventory = (Join-Path $release "ocr-baseline-$version") + ".candidate.json"
    $candidateTool = Join-Path $PSScriptRoot "prepare-ocr-inputs.py"
    if ($PrepareOcrInputs) {
        if ($PrepareOcrRuntime -or $Update -or $BaselineZip -or $PreparedOcrRoot -or $InputApprovalSha256 -or $ApprovalManifest -or $ApprovalSha256 -or $ImportProductImages) { throw "PrepareOcrInputs is an isolated candidate collection step." }
        $toolPython = Get-BandoPackagingPython $repo $toolWork
        & $toolPython -I -B $candidateTool prepare $inputCandidate
        if ($LASTEXITCODE -ne 0) { throw "OCR input candidate collection failed." }
        exit 0
    }
    if ($PrepareOcrRuntime -and ($Update -or $BaselineZip -or $PreparedOcrRoot -or $ImportProductImages -or $ApprovalManifest -or $ApprovalSha256)) { throw "PrepareOcrRuntime only builds a new candidate." }
    if ($PrepareOcrRuntime -and $version -ne '0.8.1') { throw "This candidate preparation entrypoint is for v0.8.1." }
    if ($InputApprovalSha256) {
        if ($version -ne '0.8.1' -or $Update -or $PreparedOcrRoot) { throw "InputApprovalSha256 applies only to the new v0.8.1 candidate." }
        Assert-Sha256 $inputInventory $InputApprovalSha256
        $env:BANDO_OCR_INPUT_DIR = $inputCandidate
        $env:BANDO_OCR_INPUT_MANIFEST = $inputInventory
        $env:BANDO_OCR_INPUT_SHA256 = $InputApprovalSha256
    }
    $ocrFingerprint = Get-BandoOcrFingerprint $repo
    $newBaseline = Test-BandoNewOcrBaselineVersion $version ([bool]$Update)
    if ($newBaseline -and $BaselineZip) { throw "v0.8.1 establishes a new OCR baseline. Do not supply a previous ZIP." }
    if ($newBaseline) {
        $Full = $true
        Write-Host "[OCR] v0.8.1: establish a new full OCR baseline. Previous installation and ZIP are not inspected."
    }
    if ($PreparedOcrRoot -and !$Full) { throw "Prepared OCR is supported only for an explicit full package." }
    if ($Full -and ($Update -or $BaselineZip)) { throw "Select either -Full or update packaging, not both." }
    $baseline = $null
    if (!$Full) { $baseline = Find-BandoFullOcrBaseline $release $ocrFingerprint $BaselineZip }
    if ($BaselineZip -and !$baseline) { throw "Specified full ZIP is missing required OCR components or its identity is incompatible." }
    $cache = Join-Path $release ("ocr-cache-" + $ocrFingerprint)
    $configuredRuntime = $null
    if (!$newBaseline) {
        $configuredRuntime = $env:BANDO_OCR_RUNTIME_DIR
        if (!$configuredRuntime) { $configuredRuntime = [Environment]::GetEnvironmentVariable('BANDO_OCR_RUNTIME_DIR','User') }
    }
    $referenceRoot = $null
    # An explicitly requested update may verify an existing compatible
    # installed tree instead of a full ZIP. Never create or relabel OCR here.
    if ($Update -and !$baseline) {
        foreach ($candidate in @($configuredRuntime,$cache,(Join-Path $release "ocr"),(Join-Path $repo "ocr"))) {
            if (!$candidate) { continue }
            if ((Test-OcrBundle $candidate) -and (Test-BandoOcrIdentity $candidate $ocrFingerprint)) {
                $referenceRoot = (Resolve-Path -LiteralPath $candidate).Path
                break
            }
        }
        if (!$referenceRoot) { throw "Update blocked: no compatible full ZIP or existing OCR runtime. Use -BaselineZip for an existing full archive, or BANDO_OCR_RUNTIME_DIR for the approved runtime." }
    }
    $includeOcr = !$baseline -and !$referenceRoot
    $packageType = if ($includeOcr) { "full" } else { "update" }
    $suffix = if ($includeOcr) { "-windows-x64.zip" } else { "-update-x64.zip" }
    if ($ImportProductImages) { $suffix = $suffix.Replace(".zip", "-image-migration.zip") }
    $zip = Join-Path $release ("BANDO-HUB-v" + $version + $suffix)
    Write-Host "[IMAGES] Migration enabled: $([bool]$ImportProductImages)"
    Write-Host "[PACKAGE] $packageType"
    if ($baseline) { Write-Host "[OCR] Reusing compatible installed OCR. Full baseline: $baseline" }
    elseif ($referenceRoot) { Write-Host "[OCR] Reusing compatible existing runtime without bundling: $referenceRoot" }
    elseif (!$Full) { Write-Host "[OCR] No compatible full baseline found. Full package selected. Use -Update to require OCR-free packaging." }
    $targetDir = Join-Path $repo "egui-app\target"
    $ocrSource = $null
    # Ordinary v0.8.1 builds use pinned upstream sources, not manually
    # approved external trees. The inventory is a build integrity snapshot.
    $pinnedFresh = $newBaseline -and !$PreparedOcrRoot -and !$PrepareOcrRuntime -and !$InputApprovalSha256 -and !$ApprovalManifest -and !$ApprovalSha256
    if ($pinnedFresh) {
        $toolPython = Get-BandoPackagingPython $repo $toolWork
        $pythonArchive = Join-Path $release "packaging-tools\python-3.11.9-embed-amd64.zip"
        & $toolPython -I -B (Join-Path $PSScriptRoot "build-fresh-ocr.py") $freshRoot $pythonArchive $ocrFingerprint
        if ($LASTEXITCODE -ne 0) { throw "Fresh pinned-source OCR build failed." }
        & $toolPython -I -B $candidateTool inventory $freshRoot $freshInventory
        if ($LASTEXITCODE -ne 0) { throw "Fresh OCR integrity inventory failed." }
        $ocrSource = $freshRoot
        Write-Host "[OCR] Pinned upstream build; generated integrity inventory is not independent external approval."
        # Report all matching names at once before the candidate is cleaned
        # up. Do not retain payloads, grant exceptions or change trust.
        $candidateInventory = Get-Content -LiteralPath $freshInventory -Raw | ConvertFrom-Json
        $blocked = @(Get-BandoBlockedOcrPaths @($candidateInventory.files | ForEach-Object { [string]$_.path }))
        if ($blocked.Count -gt 0) {
            $report = Join-Path $release ("ocr-blocked-files-" + $nonce + ".txt")
            $blocked | Set-Content -LiteralPath $report -Encoding UTF8
            foreach ($relative in $blocked) { Write-Host "[OCR BLOCKED] $relative" }
            Write-Host "[OCR REPORT] $report"
            throw "OCR private-data name policy rejected $($blocked.Count) path(s). No ZIP published."
        }
    } elseif ($includeOcr -and ($newBaseline -or $PreparedOcrRoot)) {
        if ($PreparedOcrRoot) {
            # Explicit, independently prepared artifact (e.g. acceptance CI).
            $ocrSource = (Resolve-Path -LiteralPath $PreparedOcrRoot).Path
        } else {
            $candidateRelative = "release\ocr-baseline-$version"
            $ocrSource = Join-Path $repo $candidateRelative
            if (!(Test-Path -LiteralPath $ocrSource)) {
                if (!$InputApprovalSha256 -and !$env:BANDO_OCR_INPUT_SHA256 -and ![Environment]::GetEnvironmentVariable('BANDO_OCR_INPUT_SHA256','User')) {
                    if (!(Test-Path -LiteralPath $inputInventory -PathType Leaf)) {
                        throw "First run PACKAGE_WINDOWS_EGUI.cmd -PrepareOcrInputs to collect the new OCR sources. No old OCR is needed."
                    }
                    throw "Review the new input inventory, then run PACKAGE_WINDOWS_EGUI.cmd -PrepareOcrRuntime -InputApprovalSha256 with its independently verified digest."
                }
                Write-Host "[OCR] Preparing a new candidate from approved offline inputs: $ocrSource"
                & (Join-Path $PSScriptRoot "package-ocr-runtime.ps1") -TargetDir $candidateRelative
            } else {
                Write-Host "[OCR] Resuming the new v$version candidate: $ocrSource"
            }
        }
        if (!(Test-OcrBundle $ocrSource) -or !(Test-BandoOcrIdentity $ocrSource $ocrFingerprint)) {
            throw "New OCR candidate is incomplete or belongs to different source inputs. Preserve it and prepare a new approved candidate."
        }
    }
    if (!$pinnedFresh -and $newBaseline -and !$PreparedOcrRoot -and ($PrepareOcrRuntime -or (!$ApprovalManifest -and !$env:BANDO_OCR_APPROVAL_MANIFEST))) {
        $toolPython = Get-BandoPackagingPython $repo $toolWork
        & $toolPython -I -B $candidateTool inventory $ocrSource $runtimeInventory
        if ($LASTEXITCODE -ne 0) { throw "OCR candidate inventory generation failed." }
    }
    if ($PrepareOcrRuntime) {
        Write-Host "[OCR] Candidate prepared; no release ZIP created. Independently review the candidate inventory before packaging."
        exit 0
    }
    if ($newBaseline -and !$PreparedOcrRoot -and $ApprovalSha256 -and !$ApprovalManifest) {
        $ApprovalManifest = $runtimeInventory
    }
    # Approve the newly prepared candidate independently before execution or
    # publication. Retain it on failure so a second run does not rebuild it.
    if ($pinnedFresh) {
        $approval = $freshInventory
        $approvalDigest = (Get-FileHash -LiteralPath $freshInventory -Algorithm SHA256).Hash
    } else {
        $approved = Resolve-BandoOcrApproval $ApprovalManifest $ApprovalSha256
        $approval = $approved.Manifest
        $approvalDigest = $approved.Digest
    }
    if ($includeOcr) {
        # A legacy or different-version cache must never be labeled current.
        if ($ocrSource) {
            # The new candidate was selected above, not a legacy installation.
        } elseif ($configuredRuntime) {
            $ocrSource = (Resolve-Path -LiteralPath $configuredRuntime).Path
            if (!(Test-OcrBundle $ocrSource) -or !(Test-BandoOcrIdentity $ocrSource $ocrFingerprint)) {
                throw "Explicit OCR runtime is incomplete or incompatible. Rebuild the OCR bundle."
            }
        } elseif ((Test-OcrBundle $cache) -and (Test-BandoOcrIdentity $cache $ocrFingerprint)) {
            $ocrSource = $cache
        } elseif ((Test-OcrBundle (Join-Path $release "ocr")) -and (Test-BandoOcrIdentity (Join-Path $release "ocr") $ocrFingerprint)) {
            $ocrSource = Join-Path $release "ocr"
        } else {
            throw "Prepare a compatible approved OCR bundle separately with package-ocr-runtime.ps1, then reuse it. No automatic download or approval."
        }
        Assert-ApprovedOcr $ocrSource $approval $approvalDigest
    }

    New-Item -ItemType Directory -Path $stage | Out-Null
    if ($includeOcr) {
        Copy-Item -LiteralPath $ocrSource -Destination (Join-Path $stage "ocr") -Recurse
        if (!(Test-BandoOcrIdentity (Join-Path $stage "ocr") $ocrFingerprint)) { throw "Staged OCR identity mismatch." }
        & (Join-Path $PSScriptRoot "check-release-security.ps1") -OcrRoot (Join-Path $stage "ocr") -ApprovalManifest $approval -ApprovalSha256 $approvalDigest
    } elseif ($baseline) {
        & (Join-Path $PSScriptRoot "check-release-security.ps1") -BaselineZip $baseline -Fingerprint $ocrFingerprint -ApprovalManifest $approval -ApprovalSha256 $approvalDigest
    } else {
        & (Join-Path $PSScriptRoot "check-release-security.ps1") -ExistingOcrRoot $referenceRoot -Fingerprint $ocrFingerprint -ApprovalManifest $approval -ApprovalSha256 $approvalDigest
    }
    if ($LASTEXITCODE -ne 0) { throw "Release security checks failed." }
    Write-Host "[BUILD] BANDO HUB v$version (native egui, x64 Release)"
    $buildArgs = @("build", "--locked", "--release", "--manifest-path", $manifest, "--bin", "bando-hub-egui", "--target", "x86_64-pc-windows-msvc", "--target-dir", $targetDir, "--no-default-features")
    if ($ImportProductImages) { $buildArgs += @("--features", "product-image-migration") }
    & cargo.exe @buildArgs
    if ($LASTEXITCODE -ne 0) { throw "Rust release build failed (code=$LASTEXITCODE)." }
    $exe = Join-Path $targetDir "x86_64-pc-windows-msvc\release\bando-hub-egui.exe"
    if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Release EXE missing." }

    # Capture the build identity once; verify the independently extracted
    # output against these exact bytes, not a later mutable source file.
    $exeHash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
    Copy-Item -LiteralPath $exe -Destination (Join-Path $stage "BANDO-HUB.exe")
    $ocrFingerprint | Set-Content -LiteralPath (Join-Path $stage "ocr-required-id.txt") -Encoding Ascii
    if ($ImportProductImages) {
        $imageSource = Join-Path $repo "public\product-images"
        $imageMap = Get-Content -LiteralPath (Join-Path $repo "src\tauri-product-images.json") -Raw | ConvertFrom-Json
        $imageNames = @($imageMap.PSObject.Properties | ForEach-Object { [string]$_.Value } | Sort-Object -Unique)
        if ($imageNames.Count -eq 0) { throw "Product image map is empty." }
        $imageStage = Join-Path $stage "product-images"
        New-Item -ItemType Directory -Path $imageStage | Out-Null
        $imageHashes = [ordered]@{}
        foreach ($name in $imageNames) {
            if ($name -notmatch '^[a-zA-Z0-9_.-]+$' -or $name -eq "." -or $name -eq "..") { throw "Invalid mapped product image name." }
            $source = Join-Path $imageSource $name
            if (!(Test-Path -LiteralPath $source -PathType Leaf) -or (Get-Item -LiteralPath $source).Length -eq 0) { throw "Missing mapped product image: $name" }
            $imageHashes[$name] = (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash
            Copy-Item -LiteralPath $source -Destination (Join-Path $imageStage $name)
        }
        $imageHashes | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $imageStage "bando-image-pack.json") -Encoding UTF8
    }
    Copy-Item -LiteralPath (Join-Path $repo "scripts\RUN_BANDO_HUB.cmd") -Destination $stage
    @(
        "BANDO HUB v$version - Windows x64",
        $(if ($includeOcr) { "FULL PACKAGE: extract the entire ZIP before use." } else { "UPDATE ONLY: close the app and extract over the existing compatible installation. Do not delete or replace its ocr folder. If OCR is missing or incompatible, use the full package." }),
        "Run BANDO-HUB.exe directly (RUN_BANDO_HUB.cmd is optional).",
        "Keep the ocr folder next to BANDO-HUB.exe.",
        $(if ($ImportProductImages) { "MAINTENANCE: import bundled product images into the existing database and remove the verified image pack." } else { "Product images are read from the existing database. Image migration is disabled." }),
        "Close the old app and back up existing business data before upgrading.",
        "This package does not contain, initialize or replace a business database.",
        "The app binds its existing standard production database; the developer TEST launcher is not included."
    ) | Set-Content -LiteralPath (Join-Path $stage "README.txt") -Encoding UTF8

    # Record the actual checkout and EXE identity in the production ZIP.
    $commit = (& git rev-parse HEAD)
    if ($LASTEXITCODE -ne 0 -or $commit -notmatch '^[0-9a-f]{40}$') { throw "Cannot verify source checkout." }
    [ordered]@{
        commit = $commit
        executableSha256 = $exeHash
        architecture = "Windows x64"
        version = $version
        packageType = $packageType
        productImageMigration = [bool]$ImportProductImages
        ocrFingerprint = $ocrFingerprint
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $stage "build-info.json") -Encoding UTF8

    # Include all files (including hidden files), then verify the relocated ZIP.
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($stage, $zipStage)
    [IO.Compression.ZipFile]::ExtractToDirectory($zipStage, $extracted)
    $unpackedExe = Join-Path $extracted "BANDO-HUB.exe"
    if (!(Test-Path -LiteralPath (Join-Path $extracted "RUN_BANDO_HUB.cmd") -PathType Leaf)) { throw "Packaged launcher missing." }
    if (!(Test-Path -LiteralPath $unpackedExe -PathType Leaf)) { throw "Packaged EXE missing." }
    if ($exeHash -ne (Get-FileHash -LiteralPath $unpackedExe -Algorithm SHA256).Hash) { throw "Extracted EXE hash mismatch." }
    if ($ImportProductImages) {
        foreach ($name in $imageNames) {
            $unpacked = Join-Path (Join-Path $extracted "product-images") $name
            if (!(Test-Path -LiteralPath $unpacked -PathType Leaf)) { throw "Extracted product image missing: $name" }
            if ($imageHashes[$name] -ne (Get-FileHash -LiteralPath $unpacked -Algorithm SHA256).Hash) { throw "Extracted product image hash mismatch: $name" }
        }
        $packedImageManifest = Join-Path $extracted "product-images\bando-image-pack.json"
        if ((Get-FileHash -LiteralPath (Join-Path $imageStage "bando-image-pack.json") -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath $packedImageManifest -Algorithm SHA256).Hash) { throw "Extracted image manifest hash mismatch." }
    } elseif (Test-Path -LiteralPath (Join-Path $extracted "product-images")) {
        throw "Ordinary package unexpectedly includes migration images."
    }
    if ((Get-Content -LiteralPath (Join-Path $extracted "ocr-required-id.txt") -Raw).Trim() -cne $ocrFingerprint) { throw "Extracted OCR requirement mismatch." }
    if ($includeOcr) {
        if (!(Test-BandoOcrIdentity (Join-Path $extracted "ocr") $ocrFingerprint)) { throw "Extracted OCR identity mismatch." }
        Assert-ApprovedOcr (Join-Path $extracted "ocr") $approval $approvalDigest
        & (Join-Path $PSScriptRoot "verify-packaged-ocr.ps1") -OcrRoot (Join-Path $extracted "ocr")
        if ($LASTEXITCODE -ne 0) { throw "Extracted OCR verification failed." }
    } elseif (Test-Path -LiteralPath (Join-Path $extracted "ocr")) {
        throw "Update package unexpectedly includes OCR."
    }

    # Publish only the verified archive; keep any previous same-version ZIP as backup.
    if (Test-Path -LiteralPath $zip) {
        $backup = $zip + "." + $nonce + ".bak"
        [IO.File]::Replace($zipStage, $zip, $backup)
    } else {
        [IO.File]::Move($zipStage, $zip)
    }
    if ($pinnedFresh) {
        # Save the integrity record for review/reuse, separately from the ZIP.
        Copy-Item -LiteralPath $freshInventory -Destination ($zip + ".ocr-inventory.json") -Force
        $approvalDigest | Set-Content -LiteralPath ($zip + ".ocr-inventory.sha256") -Encoding Ascii
    }
    Write-Host "[RELEASE] $zip"
    Write-Host "[SHA256] $((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash)"
    Write-Host "[NOTE] Windows application interaction and operational DB compatibility still require separate verification."
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
} finally {
    Pop-Location
    foreach ($temp in @($stage, $zipStage, $extracted, $toolWork, $freshRoot, $freshInventory)) {
        if (Test-Path -LiteralPath $temp) {
            Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}
