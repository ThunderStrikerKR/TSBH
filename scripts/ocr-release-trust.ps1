# Trust inputs must be obtained independently of the directory being verified.
# Never generate or approve an inventory during a release build.
# A process may predate Windows user-scope environment changes. Reuse the
# complete pair from one scope, never mix a path and digest from different scopes.
function Resolve-BandoOcrApproval([string]$Manifest = '', [string]$Digest = '') {
    if ($Manifest -or $Digest) {
        if (!$Manifest -or !$Digest) { throw "Supply both -ApprovalManifest and -ApprovalSha256." }
    } elseif ($env:BANDO_OCR_APPROVAL_MANIFEST -or $env:BANDO_OCR_APPROVAL_SHA256) {
        $Manifest = $env:BANDO_OCR_APPROVAL_MANIFEST
        $Digest = $env:BANDO_OCR_APPROVAL_SHA256
        if (!$Manifest -or !$Digest) { throw "Incomplete process OCR approval: set both BANDO_OCR_APPROVAL_MANIFEST and BANDO_OCR_APPROVAL_SHA256." }
    } else {
        $Manifest = [Environment]::GetEnvironmentVariable('BANDO_OCR_APPROVAL_MANIFEST','User')
        $Digest = [Environment]::GetEnvironmentVariable('BANDO_OCR_APPROVAL_SHA256','User')
    }
    if (!$Manifest -or !$Digest) {
        throw "Missing independent OCR approval. Register BANDO_OCR_APPROVAL_MANIFEST and BANDO_OCR_APPROVAL_SHA256 at Windows User scope once, or supply both approval parameters. Do not generate approval from unverified OCR."
    }
    if (!(Test-Path -LiteralPath $Manifest -PathType Leaf)) { throw "The approved OCR inventory file could not be found." }
    $path = (Resolve-Path -LiteralPath $Manifest).Path
    Assert-Sha256 $path $Digest
    return @{ Manifest=$path; Digest=$Digest }
}
function Assert-Sha256([string]$Path,[string]$Expected) {
    if ($Expected -notmatch '^[0-9a-fA-F]{64}$') { throw "Missing or invalid trusted SHA256." }
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Expected a regular, non-reparse file."
    }
    if ((Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash -ine $Expected) {
        throw "Trusted SHA256 mismatch: $($item.Name)"
    }
}

function Read-ApprovedInventory([string]$Manifest,[string]$ManifestSha256) {
    Assert-Sha256 $Manifest $ManifestSha256
    $document = Get-Content -LiteralPath $Manifest -Raw | ConvertFrom-Json
    if ($document.schemaVersion -ne 1 -or !$document.files) { throw "Invalid approval manifest." }
    $expected = @{}
    foreach ($entry in $document.files) {
        $relative = [string]$entry.path
        $hash = [string]$entry.sha256
        if (!$relative -or $relative -match '(^/|\\|:|(^|/)\.{1,2}(/|$)|//|/$)' -or $hash -notmatch '^[0-9a-fA-F]{64}$') {
            throw "Invalid approval manifest entry."
        }
        if ($expected.ContainsKey($relative)) { throw "Duplicate approval manifest entry." }
        $expected.Add($relative,$hash)
    }
    return $expected
}

# Single name policy shared by tree, archive and diagnostic inventory.
function Test-BandoBlockedOcrName([string]$Name) {
    return ($Name -match '(?i)^(?:\.env(?:\..*)?|.*\.(?:sqlite3?|db)(?:[-.].*)?|.*\.(?:bak|pfx|p12|key|xlsx|xlsm|csv))$')
}

# Only the 30 numerical test fixtures observed in the hash-pinned NumPy
# 2.4.6 wheel. No extension-wide or directory-wide exception. The independent
# inventory / pinned build and per-file SHA256 checks still apply.
function Get-BandoNumpyTestFixtures {
    return @(
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-arccos.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-arccosh.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-arcsin.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-arcsinh.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-arctan.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-arctanh.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-cbrt.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-cos.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-cosh.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-exp.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-exp2.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-expm1.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-log.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-log10.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-log1p.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-log2.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-sin.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-sinh.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-tan.csv',
        'runtime/Lib/site-packages/numpy/_core/tests/data/umath-validation-set-tanh.csv',
        'runtime/Lib/site-packages/numpy/random/tests/data/mt19937-testset-1.csv',
        'runtime/Lib/site-packages/numpy/random/tests/data/mt19937-testset-2.csv',
        'runtime/Lib/site-packages/numpy/random/tests/data/pcg64dxsm-testset-1.csv',
        'runtime/Lib/site-packages/numpy/random/tests/data/pcg64dxsm-testset-2.csv',
        'runtime/Lib/site-packages/numpy/random/tests/data/pcg64-testset-1.csv',
        'runtime/Lib/site-packages/numpy/random/tests/data/pcg64-testset-2.csv',
        'runtime/Lib/site-packages/numpy/random/tests/data/philox-testset-1.csv',
        'runtime/Lib/site-packages/numpy/random/tests/data/philox-testset-2.csv',
        'runtime/Lib/site-packages/numpy/random/tests/data/sfc64-testset-1.csv',
        'runtime/Lib/site-packages/numpy/random/tests/data/sfc64-testset-2.csv'
    )
}

function Test-BandoAllowedOcrFixture([string]$RelativePath) {
    return ((Get-BandoNumpyTestFixtures) -ccontains $RelativePath)
}

function Get-BandoBlockedOcrPaths([string[]]$RelativePaths, [switch]$Directory) {
    $blocked = @{}
    foreach ($relative in $RelativePaths) {
        $parts = $relative.TrimEnd('/').Split('/')
        $prefix = ''
        foreach ($part in $parts) {
            $prefix = if ($prefix) { "$prefix/$part" } else { $part }
            if (Test-BandoBlockedOcrName $part) {
                if (!$Directory -and $prefix -ceq $relative -and (Test-BandoAllowedOcrFixture $prefix)) { continue }
                $blocked[$prefix] = $true
            }
        }
    }
    return @($blocked.Keys | Sort-Object)
}

function Assert-ApprovedTree([string]$Root,[string]$Manifest,[string]$ManifestSha256,[string[]]$AllowedRoots) {
    Assert-Sha256 $Manifest $ManifestSha256
    $rootItem = Get-Item -LiteralPath $Root -Force -ErrorAction Stop
    if (!$rootItem.PSIsContainer) { throw "Approved tree is not a directory." }
    # Reject junctions/symlinks on the root and every ancestor.
    $ancestor = $rootItem
    while ($null -ne $ancestor) {
        if ($ancestor.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Reparse point in approved root path." }
        $ancestor = $ancestor.Parent
    }
    $prefix = $rootItem.FullName.TrimEnd('\') + '\'
    $manifestPath = (Get-Item -LiteralPath $Manifest -Force).FullName
    if ($manifestPath.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)) {
        throw "Trust manifest must be stored outside the approved tree."
    }
    $expected = Read-ApprovedInventory $Manifest $ManifestSha256
    $pending = New-Object 'System.Collections.Generic.Stack[System.IO.DirectoryInfo]'
    $pending.Push($rootItem)
    $seen = @{}
    while ($pending.Count -gt 0) {
        $dir = $pending.Pop()
        foreach ($item in @(Get-ChildItem -LiteralPath $dir.FullName -Force -ErrorAction Stop)) {
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Reparse point in approved tree." }
            $relative = $item.FullName.Substring($prefix.Length).Replace('\','/')
            $top = ($relative -split '/',2)[0]
            if ($AllowedRoots -notcontains $top) { throw "Unexpected top-level package entry: $top" }
            if ((Test-BandoBlockedOcrName $item.Name) -and ($item.PSIsContainer -or !(Test-BandoAllowedOcrFixture $relative))) {
                throw "Private data or credential-like file in approved tree: $relative"
            }
            if ($item.PSIsContainer) { $pending.Push($item); continue }
            if (!$expected.ContainsKey($relative) -or $seen.ContainsKey($relative)) { throw "Unapproved package file: $relative" }
            Assert-Sha256 $item.FullName $expected[$relative]
            $seen.Add($relative,$true)
        }
    }
    if ($seen.Count -ne $expected.Count) { throw "Approved package file missing." }
}

function Assert-ApprovedOcr([string]$Root,[string]$Manifest,[string]$ManifestSha256) {
    Assert-ApprovedTree $Root $Manifest $ManifestSha256 @('runtime','models','bundle-info.json','ocr-build-fingerprint.txt','bando-runtime-id.txt')
    foreach ($file in @('runtime\python.exe','models\PP-OCRv5_mobile_det\inference.json','models\PP-OCRv5_mobile_det\inference.pdiparams','models\PP-OCRv5_mobile_det\inference.yml','models\korean_PP-OCRv5_mobile_rec\inference.json','models\korean_PP-OCRv5_mobile_rec\inference.pdiparams','models\korean_PP-OCRv5_mobile_rec\inference.yml')) {
        if (!(Test-Path -LiteralPath (Join-Path $Root $file) -PathType Leaf)) { throw "Required OCR component missing: $file" }
    }
}

# Reuse the approved OCR payload of an existing full ZIP without extraction.
function Assert-ApprovedOcrBaseline([string]$ZipPath,[string]$Fingerprint,[string]$Manifest,[string]$ManifestSha256) {
    if ($Fingerprint -notmatch '^[0-9a-f]{64}$') { throw "Invalid required OCR identity." }
    $expected = Read-ApprovedInventory $Manifest $ManifestSha256
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($ZipPath)
    try {
        $seen = @{}
        $stamp = $null
        foreach ($entry in $archive.Entries) {
            if (!$entry.FullName.StartsWith('ocr/',[StringComparison]::OrdinalIgnoreCase)) { continue }
            $relative = $entry.FullName.Substring(4)
            if (!$relative) { continue }
            if ($relative.EndsWith('/')) {
                if ($entry.Length -ne 0) { throw "Invalid OCR directory entry." }
                if (@(Get-BandoBlockedOcrPaths @($relative) -Directory).Count -gt 0) {
                    throw "Private data or credential-like directory in OCR baseline: $relative"
                }
                continue
            }
            if ($relative -match '(^/|\\|:|(^|/)\.{1,2}(/|$)|//|/$)' -or
                @('runtime','models','bundle-info.json','ocr-build-fingerprint.txt','bando-runtime-id.txt') -notcontains ($relative -split '/',2)[0]) {
                throw "Invalid OCR baseline entry: $relative"
            }
            if (@(Get-BandoBlockedOcrPaths @($relative)).Count -gt 0) {
                throw "Private data or credential-like file in OCR baseline: $relative"
            }
            if (!$expected.ContainsKey($relative) -or $seen.ContainsKey($relative)) { throw "Unapproved or duplicate OCR baseline entry." }
            $stream = $entry.Open()
            try {
                if ((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -ine $expected[$relative]) {
                    throw "OCR baseline content differs from independent approval."
                }
            } finally { $stream.Dispose() }
            $seen.Add($relative,$true)
            if ($relative -ceq 'bando-runtime-id.txt') { $stamp = $entry }
        }
        if ($seen.Count -ne $expected.Count -or !$stamp -or $stamp.Length -gt 128) { throw "Approved OCR baseline is incomplete." }
        foreach ($required in @('runtime/python.exe','bundle-info.json',
            'models/PP-OCRv5_mobile_det/inference.json','models/PP-OCRv5_mobile_det/inference.pdiparams','models/PP-OCRv5_mobile_det/inference.yml',
            'models/korean_PP-OCRv5_mobile_rec/inference.json','models/korean_PP-OCRv5_mobile_rec/inference.pdiparams','models/korean_PP-OCRv5_mobile_rec/inference.yml')) {
            if (!$seen.ContainsKey($required)) { throw "Required OCR baseline component missing." }
        }
        $reader = [IO.StreamReader]::new($stamp.Open())
        try {
            if ($reader.ReadToEnd().Trim() -cne $Fingerprint) { throw "OCR baseline identity mismatch." }
        } finally { $reader.Dispose() }
    } finally { $archive.Dispose() }
}
