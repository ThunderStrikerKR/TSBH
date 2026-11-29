param(
    [Parameter(Mandatory=$true)][string]$OcrRoot,
    [Parameter(Mandatory=$true)][string]$ApprovalManifest,
    [Parameter(Mandatory=$true)][string]$ApprovalSha256
)
$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot "ocr-release-trust.ps1")
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Push-Location $repo
try {
    foreach ($tool in @("git.exe","cargo.exe","cargo-audit.exe","gitleaks.exe","pip-audit.exe")) {
        if (!(Get-Command $tool -ErrorAction SilentlyContinue)) { throw "Required security tool missing: $tool" }
    }
    $dirty = @(git.exe status --porcelain --untracked-files=normal)
    if ($LASTEXITCODE -ne 0 -or $dirty.Count -ne 0) { throw "Release requires a clean Git checkout." }
    & git.exe ls-files --error-unmatch egui-app/Cargo.lock | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Tracked egui Cargo.lock is required." }
    $shallow = (& git.exe rev-parse --is-shallow-repository)
    if ($LASTEXITCODE -ne 0 -or $shallow -ne "false") { throw "Full Git history is required for secret scanning." }
    # Match the CI policy: scan all reachable public heads and tags using
    # scanner defaults, no project allowlists, and full history including merges.
    $scanRoot = Join-Path ([IO.Path]::GetTempPath()) ("bando-secret-audit-" + [Guid]::NewGuid().ToString("N"))
    $oldPrompt = $env:GIT_TERMINAL_PROMPT
    try {
        $env:GIT_TERMINAL_PROMPT = "0"
        New-Item -ItemType Directory -Path $scanRoot | Out-Null
        $history = Join-Path $scanRoot "history.git"
        $hooks = Join-Path $scanRoot "hooks"
        New-Item -ItemType Directory -Path $hooks | Out-Null
        $config = Join-Path $scanRoot "strict.toml"
        $ignore = Join-Path $scanRoot "empty.gitleaksignore"
        $log = Join-Path $scanRoot "scan.log"
        Set-Content -LiteralPath $config -Value @("[extend]", "useDefault = true") -Encoding Ascii
        [IO.File]::WriteAllText($ignore, "")
        $version = (& gitleaks.exe version | Out-String).Trim()
        if ($LASTEXITCODE -ne 0 -or $version -notmatch '^v?8\.30\.1
    foreach ($lock in @("egui-app/Cargo.lock","crates/bando-data-access/Cargo.lock")) {
        & git.exe ls-files --error-unmatch $lock | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Tracked Cargo.lock required: $lock" }
        & cargo.exe audit --file (Join-Path $repo $lock)
        if ($LASTEXITCODE -ne 0) { throw "Rust dependency audit failed: $lock" }
    }
    Assert-ApprovedOcr $OcrRoot $ApprovalManifest $ApprovalSha256
    # Inspect package metadata with a separately installed trusted audit tool;
    # never start the candidate OCR interpreter before integrity checks.
    & pip-audit.exe --path (Join-Path $OcrRoot "runtime\Lib\site-packages") --strict
    if ($LASTEXITCODE -ne 0) { throw "OCR dependency audit failed." }
    & (Join-Path $PSScriptRoot "test-ocr-release-trust.ps1")
    # Existing backup/restore regression tests create synthetic temporary DBs.
    $backupOutput = & cargo.exe test --locked --manifest-path (Join-Path $repo "crates\bando-data-access\Cargo.toml") --lib backup_service::tests:: 2>&1 | Out-String
    $backupExit = $LASTEXITCODE
    Write-Host $backupOutput
    if ($backupExit -ne 0) { throw "Synthetic database backup and restore tests failed." }
    $backupResults = [regex]::Matches($backupOutput, 'test result: ok\. (\d+) passed; 0 failed; 0 ignored')
    if (!($backupResults | Where-Object { [int]$_.Groups[1].Value -ge 9 })) {
        throw "Expected at least nine passing synthetic backup/restore tests; no ignored tests."
    }
    Write-Host "[SECURITY] Required release checks passed."
    exit 0
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
} finally {
    Pop-Location
}
) { throw "Gitleaks 8.30.1 is required to match CI." }
        $selected = (& git.exe rev-parse HEAD | Out-String).Trim()
        if ($LASTEXITCODE -ne 0 -or $selected -notmatch '^[0-9a-f]{40}
    foreach ($lock in @("egui-app/Cargo.lock","crates/bando-data-access/Cargo.lock")) {
        & git.exe ls-files --error-unmatch $lock | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Tracked Cargo.lock required: $lock" }
        & cargo.exe audit --file (Join-Path $repo $lock)
        if ($LASTEXITCODE -ne 0) { throw "Rust dependency audit failed: $lock" }
    }
    Assert-ApprovedOcr $OcrRoot $ApprovalManifest $ApprovalSha256
    # Inspect package metadata with a separately installed trusted audit tool;
    # never start the candidate OCR interpreter before integrity checks.
    & pip-audit.exe --path (Join-Path $OcrRoot "runtime\Lib\site-packages") --strict
    if ($LASTEXITCODE -ne 0) { throw "OCR dependency audit failed." }
    & (Join-Path $PSScriptRoot "test-ocr-release-trust.ps1")
    # Existing backup/restore regression tests create synthetic temporary DBs.
    & cargo.exe test --locked --manifest-path (Join-Path $repo "crates\bando-data-access\Cargo.toml") backup_service::tests
    if ($LASTEXITCODE -ne 0) { throw "Synthetic database backup and restore tests failed." }
    Write-Host "[SECURITY] Required release checks passed."
    exit 0
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
} finally {
    Pop-Location
}
) { throw "Cannot identify release commit." }
        & git.exe init --bare --quiet $history
        if ($LASTEXITCODE -ne 0) { throw "Cannot initialize secret scan history." }
        # Read-only fetch from the same public repository as CI. No push or checkout.
        & git.exe -C $history -c "core.hooksPath=$hooks" fetch --quiet --no-tags "https://github.com/ThunderStrikerKR/TSBH.git" '+refs/heads/*:refs/heads/*' '+refs/tags/*:refs/tags/*'
        if ($LASTEXITCODE -ne 0) { throw "Cannot fetch complete public history." }
        & git.exe -C $history cat-file -e "$selected^{commit}" 2>$null
        if ($LASTEXITCODE -ne 0) { throw "Release commit is not in fetched public history." }
        & git.exe -C $history update-ref refs/audit/selected $selected
        if ($LASTEXITCODE -ne 0) { throw "Cannot select release commit for secret scan." }
        $isShallow = (& git.exe -C $history rev-parse --is-shallow-repository | Out-String).Trim()
        if ($LASTEXITCODE -ne 0 -or $isShallow -ne "false") { throw "Incomplete fetched Git history." }
        & git.exe -C $history config --get extensions.partialClone | Out-Null
        if ($LASTEXITCODE -ne 1) { throw "Partial clone or Git configuration error." }
        $previousErrorAction = $ErrorActionPreference
        try {
            $ErrorActionPreference = "Continue"
            & gitleaks.exe git --config $config --gitleaks-ignore-path $ignore --ignore-gitleaks-allow --redact=100 --no-banner --exit-code 42 --log-opts="--all --full-history -m" $history *> $log
            $scanExit = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $previousErrorAction
        }
        if ($scanExit -eq 42) { throw "Potential secret detected. Review locally with redaction and rotate confirmed credentials." }
        if ($scanExit -ne 0) { throw "Git secret scanner failed." }
        Write-Host "[SECURITY] Fetched reachable Git history passed strict secret scan."
    } finally {
        $env:GIT_TERMINAL_PROMPT = $oldPrompt
        if (Test-Path -LiteralPath $scanRoot) { Remove-Item -LiteralPath $scanRoot -Recurse -Force }
    }
    foreach ($lock in @("egui-app/Cargo.lock","crates/bando-data-access/Cargo.lock")) {
        & git.exe ls-files --error-unmatch $lock | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Tracked Cargo.lock required: $lock" }
        & cargo.exe audit --file (Join-Path $repo $lock)
        if ($LASTEXITCODE -ne 0) { throw "Rust dependency audit failed: $lock" }
    }
    Assert-ApprovedOcr $OcrRoot $ApprovalManifest $ApprovalSha256
    # Inspect package metadata with a separately installed trusted audit tool;
    # never start the candidate OCR interpreter before integrity checks.
    & pip-audit.exe --path (Join-Path $OcrRoot "runtime\Lib\site-packages") --strict
    if ($LASTEXITCODE -ne 0) { throw "OCR dependency audit failed." }
    & (Join-Path $PSScriptRoot "test-ocr-release-trust.ps1")
    # Existing backup/restore regression tests create synthetic temporary DBs.
    & cargo.exe test --locked --manifest-path (Join-Path $repo "crates\bando-data-access\Cargo.toml") backup_service::tests
    if ($LASTEXITCODE -ne 0) { throw "Synthetic database backup and restore tests failed." }
    Write-Host "[SECURITY] Required release checks passed."
    exit 0
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
} finally {
    Pop-Location
}
