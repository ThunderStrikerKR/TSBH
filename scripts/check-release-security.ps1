param(
    [string]$OcrRoot,
    [string]$BaselineZip,
    [string]$ExistingOcrRoot,
    [string]$Fingerprint,
    [Parameter(Mandatory=$true)][string]$ApprovalManifest,
    [Parameter(Mandatory=$true)][string]$ApprovalSha256
)
$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot "ocr-release-trust.ps1")
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Push-Location $repo
try {
    if (@($OcrRoot,$BaselineZip,$ExistingOcrRoot | Where-Object { $_ }).Count -ne 1) { throw "Select exactly one full OCR root, existing approved OCR root or compatible baseline ZIP." }
    foreach ($tool in @("git.exe")) {
        if (!(Get-Command $tool -ErrorAction SilentlyContinue)) { throw "Required security tool missing: $tool" }
    }
    $dirty = @(git.exe status --porcelain --untracked-files=normal)
    if ($LASTEXITCODE -ne 0 -or $dirty.Count -ne 0) { throw "Release requires a clean Git checkout." }
    foreach ($lock in @("egui-app/Cargo.lock","crates/bando-data-access/Cargo.lock")) {
        & git.exe ls-files --error-unmatch $lock | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Tracked Cargo.lock required: $lock" }
    }

    # Reuse successful source CI for this exact clean checkout, not an old
    # commit or a PR merge result. No local history clone or repeated Rust tests.
    $selected = (& git.exe rev-parse HEAD | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $selected -notmatch '^[0-9a-f]{40}$') { throw "Cannot identify release commit." }
    $api = "https://api.github.com/repos/ThunderStrikerKR/TSBH"
    $headers = @{ Accept = "application/vnd.github+json" }
    $runs = Invoke-RestMethod -Uri "$api/actions/runs?head_sha=$selected&per_page=100" -Headers $headers -ErrorAction Stop
    if ($runs.total_count -gt 100) { throw "CI evidence exceeds one page; review release commit." }
    $required = @{
        ".github/workflows/security-gitleaks.yml" = @("history")
        ".github/workflows/security-dependency-audit.yml" = @("rust (egui-app)", "rust (crates/bando-data-access)", "python", "xlsx-resource")
    }
    foreach ($workflow in $required.Keys) {
        $run = $runs.workflow_runs | Where-Object {
            $_.path -eq $workflow -and $_.head_sha -eq $selected -and
            $_.head_repository.full_name -eq "ThunderStrikerKR/TSBH" -and
            $_.event -in @("push", "workflow_dispatch")
        } | Sort-Object -Property id -Descending | Select-Object -First 1
        if (!$run -or $run.status -ne "completed" -or $run.conclusion -ne "success") {
            throw "Successful CI required for exact release commit: $workflow"
        }
        $jobs = Invoke-RestMethod -Uri "$api/actions/runs/$($run.id)/jobs?per_page=100" -Headers $headers -ErrorAction Stop
        if ($jobs.total_count -gt 100) { throw "Incomplete CI job evidence: $workflow" }
        foreach ($name in $required[$workflow]) {
            $match = @($jobs.jobs | Where-Object { $_.name -eq $name -and $_.head_sha -eq $selected -and $_.run_attempt -eq $run.run_attempt -and $_.status -eq "completed" -and $_.conclusion -eq "success" })
            if ($match.Count -ne 1) { throw "Required CI job did not pass: $name" }
        }
        Write-Host "[SECURITY] Verified source CI: $($run.html_url)"
    }

    if (!(Get-Command py.exe -ErrorAction SilentlyContinue)) { throw "Trusted CPython 3.11 required for OCR inventory verification." }
    $validator = Join-Path $repo "scripts/validate-ocr-audit-lock.py"
    $ciLock = Join-Path $repo "security/ocr/requirements.lock"
    if ($BaselineZip) {
        Assert-ApprovedOcrBaseline $BaselineZip $Fingerprint $ApprovalManifest $ApprovalSha256
        & py.exe -3.11 -I $validator $ciLock --baseline-zip $BaselineZip
        if ($LASTEXITCODE -ne 0) { throw "Approved baseline dependencies differ from audited CI inventory." }
        Write-Host "[SECURITY] Existing approved OCR baseline verified without repackaging."
    } elseif ($ExistingOcrRoot) {
        . (Join-Path $PSScriptRoot "ocr-package-identity.ps1")
        if ($Fingerprint -notmatch '^[0-9a-f]{64}
        if ($LASTEXITCODE -ne 0) { throw "Installed OCR dependencies differ from audited CI inventory." }
        # Inspect package metadata with a separately installed trusted audit tool;
        # never start the candidate OCR interpreter before integrity checks.
        & git.exe ls-files --error-unmatch security/auditor/win32-requirements.lock | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Tracked Windows auditor lock required." }
        & py.exe -3.11 -I (Join-Path $repo "scripts/run-locked-auditor.py") --site-packages (Join-Path $OcrRoot "runtime\Lib\site-packages")
        if ($LASTEXITCODE -ne 0) { throw "Locked auditor or OCR dependency audit failed." }
    }
    Write-Host "[SECURITY] Required release checks passed."
    exit 0
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
} finally {
    Pop-Location
}
 -or !(Test-BandoOcrIdentity $ExistingOcrRoot $Fingerprint)) { throw "Existing OCR identity mismatch." }
        Assert-ApprovedOcr $ExistingOcrRoot $ApprovalManifest $ApprovalSha256
        # Verify the same inventory as the ZIP path without running OCR or
        # installing the auditor; source dependency CI remains mandatory.
        & py.exe -3.11 -I $validator $ciLock --site-packages (Join-Path $ExistingOcrRoot "runtime\Lib\site-packages")
        if ($LASTEXITCODE -ne 0) { throw "Existing OCR dependencies differ from audited CI inventory." }
        Write-Host "[SECURITY] Existing approved OCR tree verified without repackaging."
    } else {
        Assert-ApprovedOcr $OcrRoot $ApprovalManifest $ApprovalSha256
        & py.exe -3.11 -I $validator $ciLock --site-packages (Join-Path $OcrRoot "runtime\Lib\site-packages")
        if ($LASTEXITCODE -ne 0) { throw "Installed OCR dependencies differ from audited CI inventory." }
        # Inspect package metadata with a separately installed trusted audit tool;
        # never start the candidate OCR interpreter before integrity checks.
        & git.exe ls-files --error-unmatch security/auditor/win32-requirements.lock | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Tracked Windows auditor lock required." }
        & py.exe -3.11 -I (Join-Path $repo "scripts/run-locked-auditor.py") --site-packages (Join-Path $OcrRoot "runtime\Lib\site-packages")
        if ($LASTEXITCODE -ne 0) { throw "Locked auditor or OCR dependency audit failed." }
    }
    Write-Host "[SECURITY] Required release checks passed."
    exit 0
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
} finally {
    Pop-Location
}
